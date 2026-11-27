//! Helpers for hardware-in-the-loop tests over the MCU <-> Pi UART.
//!
//! Environment:
//! - `LEDAW_PORT` (default `/dev/ttyAMA4`)
//! - `LEDAW_BAUD` (default `115200`)

use std::io::{ErrorKind, Read, Write};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use protocol::{Decoder, Error, MAX_WIRE, encode_frame};

pub const TIMEOUT: Duration = Duration::from_secs(1);

pub struct Link {
    port: Box<dyn serialport::SerialPort>,
    decoder: Decoder,
}

/// What came back from the MCU.
pub type Received = Result<(u8, Vec<u8>), Error>;

impl Link {
    pub fn open(path: &str, baud: u32) -> Self {
        let port = serialport::new(path, baud)
            .timeout(Duration::from_millis(20))
            .open()
            .unwrap_or_else(|e| panic!("open {path} at {baud}: {e}"));
        Self {
            port,
            decoder: Decoder::new(),
        }
    }

    pub fn send(&mut self, tag: u8, payload: &[u8]) {
        let mut buf = [0u8; MAX_WIRE];
        let n = encode_frame(tag, payload, &mut buf).unwrap();
        self.write_raw(&buf[..n]);
    }

    /// Writes bytes as-is, for sending deliberately broken data.
    pub fn write_raw(&mut self, bytes: &[u8]) {
        self.port.write_all(bytes).unwrap();
        self.port.flush().unwrap();
    }

    /// Waits for the next frame (or frame error) from the MCU.
    pub fn recv(&mut self) -> Received {
        let deadline = Instant::now() + TIMEOUT;
        let mut byte = [0u8; 1];
        loop {
            assert!(
                Instant::now() < deadline,
                "no frame from MCU within {TIMEOUT:?}"
            );
            match self.port.read(&mut byte) {
                Ok(1) => {
                    if let Some(r) = self.decoder.push(byte[0]) {
                        return r.map(|f| (f.tag, f.payload.to_vec()));
                    }
                }
                Ok(_) => {}
                Err(e) if e.kind() == ErrorKind::TimedOut => {}
                Err(e) => panic!("serial read: {e}"),
            }
        }
    }

    /// Discards everything until the line has been quiet for a moment,
    /// and resets the decoder.
    pub fn drain(&mut self) {
        let mut buf = [0u8; 256];
        while self.port.read(&mut buf).is_ok_and(|n| n > 0) {}
        self.decoder = Decoder::new();
    }
}

/// The shared link. Tests take turns because they hold this lock.
pub fn link() -> MutexGuard<'static, Link> {
    static LINK: OnceLock<Mutex<Link>> = OnceLock::new();
    let link = LINK.get_or_init(|| {
        let path = std::env::var("LEDAW_PORT").unwrap_or_else(|_| "/dev/ttyAMA4".into());
        let baud = std::env::var("LEDAW_BAUD").map_or(115_200, |b| b.parse().unwrap());
        Mutex::new(Link::open(&path, baud))
    });
    // A failed test poisons the lock; the link itself is still fine.
    let mut guard = link.lock().unwrap_or_else(|e| e.into_inner());
    guard.drain();
    guard
}
