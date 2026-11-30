use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::sleep;
use std::time::Duration;

use gpiocdev::Request;
use gpiocdev::line::Value;
use raylib::prelude::*;
use spidev::{SpiModeFlags, Spidev, SpidevOptions};

use crate::input::Event;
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

static STOP: AtomicBool = AtomicBool::new(false);

pub struct Screen {
    spi: Spidev,
    gpio: Request,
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
        let mut screen = Self { spi, gpio };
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

    pub fn poll_events(&self, _rl: &RaylibHandle) -> Vec<Event> {
        Vec::new()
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
