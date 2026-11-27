//! The MCU <-> Pi link protocol, shared by `firmware` and `app`.
//!
//! One UART carries several logical channels. Every message is a frame:
//!
//! ```text
//! COBS( tag ‖ payload ‖ crc16_le(tag ‖ payload) ) ‖ 0x00
//! ```
//!
//! - `tag` (first byte) says which channel the frame belongs to, see [`tag`].
//! - COBS removes every 0x00 from the frame, so 0x00 always means "end of
//!   frame" and a receiver can resync on it.
//! - The CRC catches corrupted frames, which are dropped.

#![cfg_attr(not(test), no_std)]

mod frame;
mod state;

pub use frame::{Decoder, Frame, MAX_PAYLOAD, MAX_WIRE, crc16, encode_frame};
pub use state::State;

/// Channel tags. Each direction has its own tag space.
pub mod tag {
    /// MCU -> Pi: a [`State`](crate::State) snapshot.
    pub const STATE: u8 = 0x01;
    /// MCU -> Pi: raw MIDI-in bytes. Pi -> MCU: raw bytes for MIDI out.
    pub const MIDI: u8 = 0x02;
    /// MCU -> Pi, `link_echo` test firmware only: payload is one [`Error`](crate::Error) code.
    pub const TEST_ERROR: u8 = 0xEE;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Error {
    /// Output buffer too small, or an incoming frame longer than the max.
    Overflow = 1,
    /// Bytes between two 0x00s weren't valid COBS.
    Cobs = 2,
    /// Decoded frame has no room for a tag and CRC.
    TooShort = 3,
    /// CRC mismatch.
    BadCrc = 4,
}
