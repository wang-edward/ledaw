//! Link loopback for the `hil` tests: cargo embed --example link_echo
//!
//! Decodes frames arriving on the Pi UART and sends each valid one straight
//! back. Bad frames are answered with `tag::TEST_ERROR` and the error code.

#![no_std]
#![no_main]

use defmt::{info, warn};
use defmt_rtt as _;
use hal::uart::{DataBits, StopBits, UartConfig, UartPeripheral};
use panic_probe as _;
use protocol::{Decoder, MAX_WIRE, encode_frame, tag};
use rp235x_hal::clocks::init_clocks_and_plls;
use rp235x_hal::fugit::RateExtU32;
use rp235x_hal::{self as hal, entry};
use rp235x_hal::{Clock, pac};

/// Tell the Boot ROM about our application
#[unsafe(link_section = ".start_block")]
#[used]
pub static IMAGE_DEF: hal::block::ImageDef = hal::block::ImageDef::secure_exe();

/// Must match `LEDAW_BAUD` on the Pi side.
const BAUD: u32 = 115_200;

#[entry]
fn main() -> ! {
    info!("link_echo: echoing frames at {} baud", BAUD);
    let mut pac = pac::Peripherals::take().unwrap();
    let mut watchdog = hal::Watchdog::new(pac.WATCHDOG);
    let sio = hal::Sio::new(pac.SIO);

    // The board uses a 12 MHz crystal.
    let external_xtal_freq_hz = 12_000_000u32;
    let clocks = init_clocks_and_plls(
        external_xtal_freq_hz,
        pac.XOSC,
        pac.CLOCKS,
        pac.PLL_SYS,
        pac.PLL_USB,
        &mut pac.RESETS,
        &mut watchdog,
    )
    .ok()
    .unwrap();

    let pins = hal::gpio::Pins::new(
        pac.IO_BANK0,
        pac.PADS_BANK0,
        sio.gpio_bank0,
        &mut pac.RESETS,
    );

    let uart_pins = (pins.gpio0.into_function(), pins.gpio1.into_function());
    let uart = UartPeripheral::new(pac.UART0, uart_pins, &mut pac.RESETS)
        .enable(
            UartConfig::new(BAUD.Hz(), DataBits::Eight, None, StopBits::One),
            clocks.peripheral_clock.freq(),
        )
        .unwrap();

    let mut decoder = Decoder::new();
    let mut tx = [0u8; MAX_WIRE];
    let mut frames = 0u32;

    loop {
        let mut rx = [0u8; 32];
        // Rx errors (e.g. FIFO overrun) just corrupt a frame, which the decoder reports.
        let Ok(count) = uart.read_raw(&mut rx) else {
            continue;
        };
        for &byte in &rx[..count] {
            let Some(result) = decoder.push(byte) else {
                continue;
            };
            let n = match result {
                Ok(frame) => {
                    frames = frames.wrapping_add(1);
                    encode_frame(frame.tag, frame.payload, &mut tx)
                }
                Err(e) => {
                    warn!("bad frame: {}", defmt::Debug2Format(&e));
                    encode_frame(tag::TEST_ERROR, &[e as u8], &mut tx)
                }
            }
            .unwrap();
            uart.write_full_blocking(&tx[..n]);
            if frames.is_multiple_of(100) {
                info!("{} frames echoed", frames);
            }
        }
    }
}
