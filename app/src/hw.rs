use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::sleep;
use std::time::Duration;

use gpiocdev::Request;
use gpiocdev::line::Value;
use protocol::{Decoder, Message, State};
use raylib::prelude::*;
use serialport::SerialPort;
use spidev::{SpiModeFlags, Spidev, SpidevOptions};

use crate::input::{Event, EventType, Input, Key, Mods};
use crate::interface::{HEIGHT, WIDTH};

const DC: u32 = 6;
const RST: u32 = 5;

const INIT: &[(u8, &[u8])] = &[
    (0xFD, &[0x12]),
    (0xFD, &[0xB1]),
    (0xAE, &[]),
    (0xA4, &[]),
    (0x15, &[0x00, 0x7F]),
    (0x75, &[0x00, 0x7F]),
    (0xB3, &[0xF1]),
    (0xCA, &[0x7F]),
    (0xA0, &[0x74]),
    (0xA1, &[0x00]),
    (0xA2, &[0x00]),
    (0xAB, &[0x01]),
    (0xB4, &[0xA0, 0xB5, 0x55]),
    (0xC1, &[0xC8, 0x80, 0xC0]),
    (0xC7, &[0x0F]),
    (0xB1, &[0x32]),
    (0xB2, &[0xA4, 0x00, 0x00]),
    (0xBB, &[0x17]),
    (0xB6, &[0x01]),
    (0xBE, &[0x05]),
    (0xA6, &[]),
];

const KEYS: [[Option<Key>; 14]; 3] = {
    use Key::*;
    [
        [
            Some(Grave),
            Some(One),
            Some(Two),
            Some(Three),
            Some(Four),
            Some(Five),
            Some(Six),
            Some(Seven),
            Some(Eight),
            Some(Nine),
            Some(Zero),
            Some(Semicolon),
            Some(Period),
            Some(Backspace),
        ],
        [
            Some(LeftSuper),
            Some(LeftShift),
            Some(Escape),
            Some(W),
            Some(E),
            Some(R),
            Some(Y),
            Some(G),
            Some(M),
            Some(U),
            Some(I),
            Some(O),
            Some(P),
            None,
        ],
        [
            Some(A),
            Some(S),
            Some(D),
            Some(Z),
            Some(X),
            Some(Space),
            Some(V),
            Some(B),
            Some(N),
            Some(H),
            Some(J),
            Some(K),
            Some(L),
            Some(Enter),
        ],
    ]
};

const BUTTONS: [Key; 4] = [Key::F9, Key::F10, Key::F11, Key::F12];

static STOP: AtomicBool = AtomicBool::new(false);

pub struct Screen {
    spi: Spidev,
    gpio: Request,
    uart: Box<dyn SerialPort>,
    decoder: Decoder,
    state: Option<State>,
}

impl Screen {
    pub fn open() -> Self {
        ctrlc::set_handler(|| STOP.store(true, Ordering::Relaxed)).expect("set Ctrl-C handler");
        let mut spi = Spidev::open("/dev/spidev0.0").expect("open SPI");
        spi.configure(
            &SpidevOptions::new()
                .max_speed_hz(10_000_000)
                .mode(SpiModeFlags::SPI_MODE_3)
                .build(),
        )
        .expect("configure SPI");
        let gpio = Request::builder()
            .on_chip("/dev/gpiochip0")
            .with_consumer("ssd1351")
            .with_lines(&[DC, RST])
            .as_output(Value::Active)
            .request()
            .expect("open GPIO");
        let uart = serialport::new("/dev/ttyAMA4", protocol::BAUD)
            .timeout(Duration::ZERO)
            .open()
            .expect("open UART");
        let mut screen = Self {
            spi,
            gpio,
            uart,
            decoder: Decoder::default(),
            state: None,
        };
        for value in [Value::Active, Value::Inactive, Value::Active] {
            screen.gpio.set_value(RST, value).expect("set RST");
            sleep(Duration::from_millis(100));
        }
        for (cmd, data) in INIT {
            screen.command(*cmd, data);
        }
        sleep(Duration::from_millis(100));
        screen.command(0xAF, &[]);
        screen
    }

    pub fn poll_events(&mut self, _rl: &RaylibHandle) -> Vec<Input> {
        let mut bytes = vec![0; self.uart.bytes_to_read().expect("poll UART") as usize];
        self.uart.read_exact(&mut bytes).expect("read UART");
        let mut events = Vec::new();
        for byte in bytes {
            if let Some(Message::State(state)) = self.decoder.push(byte) {
                if let Some(previous) = &self.state {
                    events.extend(diff(previous, &state));
                }
                self.state = Some(state);
            }
        }
        for event in &events {
            if let Input::Key(Event {
                ty,
                key: key @ (Key::F9 | Key::F10 | Key::F11 | Key::F12),
                ..
            }) = event
            {
                println!("{key:?} {ty:?}");
            }
        }
        events
    }

    pub fn present(&mut self, target: &RenderTexture2D) {
        let mut pixels = [0u16; (WIDTH * HEIGHT) as usize];
        // TODO: use target.load_image() once raysan5/raylib#6459 is fixed
        unsafe {
            ffi::rlEnableFramebuffer(target.id);
            ffi::rlCopyFramebuffer(
                0,
                0,
                WIDTH,
                HEIGHT,
                PixelFormat::PIXELFORMAT_UNCOMPRESSED_R5G6B5 as i32,
                pixels.as_mut_ptr().cast(),
            );
            ffi::rlDisableFramebuffer();
        }
        let frame: Vec<u8> = pixels.iter().flat_map(|p| p.to_be_bytes()).collect();
        self.command(0x15, &[0x00, 0x7F]);
        self.command(0x75, &[0x00, 0x7F]);
        self.command(0x5C, &frame);
    }

    pub fn should_close(&self, rl: &RaylibHandle) -> bool {
        rl.window_should_close() || STOP.load(Ordering::Relaxed)
    }

    fn command(&mut self, cmd: u8, data: &[u8]) {
        self.gpio.set_value(DC, Value::Inactive).expect("set DC");
        self.spi.write_all(&[cmd]).expect("write SPI");
        self.gpio.set_value(DC, Value::Active).expect("set DC");
        for chunk in data.chunks(4096) {
            self.spi.write_all(chunk).expect("write SPI");
        }
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        self.command(0xAE, &[]);
    }
}

pub fn key_to_midi(key: Key) -> Option<u8> {
    use Key::*;
    Some(match key {
        A => 48,
        W => 49,
        S => 50,
        E => 51,
        D => 52,
        Z => 53,
        R => 54,
        X => 55,
        Y => 56,
        Space => 57,
        G => 58,
        V => 59,
        B => 60,
        M => 61,
        N => 62,
        U => 63,
        H => 64,
        J => 65,
        I => 66,
        K => 67,
        O => 68,
        L => 69,
        P => 70,
        Enter => 71,
        _ => return None,
    })
}

fn diff(before: &State, after: &State) -> Vec<Input> {
    let held_before = held(before);
    let held_after = held(after);
    let mods = match (
        held_after.contains(&Key::LeftShift),
        held_after.contains(&Key::LeftSuper),
    ) {
        (false, false) => Mods::None,
        (true, false) => Mods::Shift,
        (false, true) => Mods::Meta,
        (true, true) => Mods::ShiftMeta,
    };
    let event = |ty, key| Input::Key(Event { ty, key, mods });
    let pressed = held_after
        .iter()
        .filter(|key| !held_before.contains(key))
        .map(|&key| event(EventType::KeyPress, key));
    let released = held_before
        .iter()
        .filter(|key| !held_after.contains(key))
        .map(|&key| event(EventType::KeyRelease, key));
    let turned = before
        .encoders
        .iter()
        .zip(&after.encoders)
        .enumerate()
        .filter_map(|(knob, (before, after))| {
            let delta = after.count.wrapping_sub(before.count);
            (delta != 0).then_some(Input::Turn { knob, delta })
        });
    pressed.chain(released).chain(turned).collect()
}

fn held(state: &State) -> Vec<Key> {
    let matrix = KEYS.iter().zip(state.matrix).flat_map(|(keys, row)| {
        keys.iter()
            .enumerate()
            .filter(move |(column, _)| row & 1 << column != 0)
            .filter_map(|(_, key)| *key)
    });
    let buttons = BUTTONS
        .iter()
        .zip(&state.encoders)
        .filter(|(_, encoder)| encoder.pressed)
        .map(|(&button, _)| button);
    matrix.chain(buttons).collect()
}
