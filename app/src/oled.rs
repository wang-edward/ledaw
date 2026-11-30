use std::error::Error;
use std::io::Write;
use std::thread::sleep;
use std::time::Duration;

use gpiocdev::Request;
use gpiocdev::line::Value;
use raylib::prelude::Color;
use spidev::{SpiModeFlags, Spidev, SpidevOptions};

use crate::interface::WIDTH;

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

pub struct Oled {
    spi: Spidev,
    gpio: Request,
}

impl Oled {
    pub fn new() -> Result<Self, Box<dyn Error>> {
        let mut spi = Spidev::open("/dev/spidev0.0")?;
        spi.configure(
            &SpidevOptions::new()
                .max_speed_hz(10_000_000)
                .mode(SpiModeFlags::SPI_MODE_3)
                .build(),
        )?;
        let gpio = Request::builder()
            .on_chip("/dev/gpiochip0")
            .with_consumer("ssd1351")
            .with_lines(&[DC, RST])
            .as_output(Value::Active)
            .request()?;
        let mut oled = Self { spi, gpio };
        for value in [Value::Active, Value::Inactive, Value::Active] {
            oled.gpio.set_value(RST, value)?;
            sleep(Duration::from_millis(100));
        }
        for (cmd, data) in INIT {
            oled.command(*cmd, data)?;
        }
        sleep(Duration::from_millis(100));
        oled.command(0xAF, &[])?;
        Ok(oled)
    }

    pub fn show(&mut self, pixels: &[Color]) -> Result<(), Box<dyn Error>> {
        let frame: Vec<u8> = pixels
            .chunks(WIDTH as usize)
            .rev()
            .flatten()
            .flat_map(|c| {
                (u16::from(c.r >> 3) << 11 | u16::from(c.g >> 2) << 5 | u16::from(c.b >> 3))
                    .to_be_bytes()
            })
            .collect();
        self.command(0x15, &[0x00, 0x7F])?;
        self.command(0x75, &[0x00, 0x7F])?;
        self.command(0x5C, &frame)
    }

    fn command(&mut self, cmd: u8, data: &[u8]) -> Result<(), Box<dyn Error>> {
        self.gpio.set_value(DC, Value::Inactive)?;
        self.spi.write_all(&[cmd])?;
        self.gpio.set_value(DC, Value::Active)?;
        for chunk in data.chunks(4096) {
            self.spi.write_all(chunk)?;
        }
        Ok(())
    }
}

impl Drop for Oled {
    fn drop(&mut self) {
        let _ = self.command(0xAE, &[]);
    }
}
