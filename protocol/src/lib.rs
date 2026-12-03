#![no_std]

use postcard::experimental::max_size::MaxSize;
use serde::{Deserialize, Serialize};

const CRC: crc::Crc<u16> = crc::Crc::<u16>::new(&crc::CRC_16_IBM_3740);

pub const BAUD: u32 = 115_200;
// Wire: COBS(postcard(Message) followed by little-endian CRC-16), then 0.
const MAX_BODY: usize = Message::POSTCARD_MAX_SIZE + 2;
pub const MAX_WIRE: usize = cobs::max_encoding_length(MAX_BODY) + 1;

#[derive(Debug, Default, PartialEq, Serialize, Deserialize, MaxSize)]
pub struct State {
    pub matrix: [u16; 3],
}

/// Postcard uses the variant index on the wire.
#[derive(Debug, PartialEq, Serialize, Deserialize, MaxSize)]
pub enum Message {
    State(State),
}

pub fn encode<'a>(msg: &Message, out: &'a mut [u8; MAX_WIRE]) -> &'a [u8] {
    let mut body = [0; MAX_BODY];
    let packet = postcard::ser_flavors::crc::to_slice_u16(msg, &mut body, CRC.digest())
        .expect("buffer sized for Message and CRC");
    let n = cobs::encode(packet, out);
    out[n] = 0;
    &out[..=n]
}

#[derive(Default)]
pub struct Decoder {
    buf: [u8; MAX_WIRE],
    len: usize,
}

impl Decoder {
    pub fn push(&mut self, byte: u8) -> Option<Message> {
        match byte {
            0 => {
                let len = core::mem::take(&mut self.len);
                // A full buffer has no room for the delimiter. Discard the entire frame.
                if len == MAX_WIRE {
                    return None;
                }
                decode(&mut self.buf[..len])
            }
            _ => {
                if let Some(slot) = self.buf.get_mut(self.len) {
                    *slot = byte;
                    self.len += 1;
                }
                None
            }
        }
    }
}

fn decode(buf: &mut [u8]) -> Option<Message> {
    let n = cobs::decode_in_place(buf).ok()?;
    let (msg, rest) =
        postcard::de_flavors::crc::take_from_bytes_u16(&buf[..n], CRC.digest()).ok()?;
    rest.is_empty().then_some(msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message() -> Message {
        Message::State(State {
            matrix: [0x0001, 0x8000, 0x1234],
        })
    }

    fn decode_stream<'a>(bytes: impl IntoIterator<Item = &'a u8>) -> Option<Message> {
        let mut decoder = Decoder::default();
        bytes.into_iter().find_map(|&b| decoder.push(b))
    }

    #[test]
    fn identity() {
        let mut out = [0; MAX_WIRE];
        let wire = encode(&message(), &mut out);
        assert_eq!(decode_stream(wire), Some(message()));
    }

    #[test]
    fn state_wire_format() {
        let mut out = [0; MAX_WIRE];
        let wire = encode(&message(), &mut out);
        assert_eq!(wire, [1, 9, 1, 0x80, 0x80, 2, 0xb4, 0x24, 0xc9, 0x93, 0]);
    }

    #[test]
    fn largest_state_fits() {
        let msg = Message::State(State {
            matrix: [u16::MAX; 3],
        });
        let mut out = [0; MAX_WIRE];
        let wire = encode(&msg, &mut out);
        assert_eq!(decode_stream(wire), Some(msg));
    }

    #[test]
    fn rejects_old_state_and_trailing_payload() {
        // The second fixture adds a byte after a valid idle packet and its CRC.
        let old = [3, 1, 1, 1, 6, 0x80, 0x34, 0x12, 0x77, 0xcc, 0];
        let trailing = [1, 1, 1, 1, 4, 0xc0, 0x84, 0xab, 0];
        assert_eq!(decode_stream(&old), None);
        assert_eq!(decode_stream(&trailing), None);
    }

    #[test]
    fn skips_garbage() {
        let mut out = [0; MAX_WIRE];
        let wire = encode(&message(), &mut out);
        let garbage = [0x55; 2 * MAX_WIRE];
        let stream = garbage.iter().chain(&[0]).chain(wire);
        assert_eq!(decode_stream(stream), Some(message()));
    }

    #[test]
    fn rejects_corruption() {
        let mut out = [0; MAX_WIRE];
        let wire = encode(&message(), &mut out);
        for i in 0..wire.len() - 1 {
            let mut bad = [0; MAX_WIRE];
            bad[..wire.len()].copy_from_slice(wire);
            bad[i] ^= 0x01;
            assert_eq!(decode_stream(&bad[..wire.len()]), None, "byte {i}");
        }
    }
}
