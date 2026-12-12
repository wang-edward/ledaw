#![no_std]

use postcard::experimental::max_size::MaxSize;
use serde::{Deserialize, Serialize};

const CRC: crc::Crc<u16> = crc::Crc::<u16>::new(&crc::CRC_16_IBM_3740);

pub const BAUD: u32 = 115_200;
const MAX_BODY: usize = Message::POSTCARD_MAX_SIZE + 2;
pub const MAX_WIRE: usize = cobs::max_encoding_length(MAX_BODY) + 1;

#[derive(Debug, PartialEq, Serialize, Deserialize, MaxSize)]
pub struct State {
    pub matrix: [u16; 3],
    pub encoders: [i16; 4],
}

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
            0 => match core::mem::take(&mut self.len) {
                MAX_WIRE => None, // message overran buffer
                len => decode(&mut self.buf[..len]),
            },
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
            encoders: [-3; 4],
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
    fn largest_message_fits_max_wire() {
        let msg = Message::State(State {
            matrix: [u16::MAX; 3],
            encoders: [i16::MIN; 4],
        });
        let mut out = [0; MAX_WIRE];
        let wire = encode(&msg, &mut out);
        assert_eq!(decode_stream(wire), Some(msg));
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

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
    }

    #[test]
    fn fuzz_random_streams_and_roundtrips() {
        let mut rng = Rng(0x1234_5678_9abc_def1);
        let mut decoder = Decoder::default();
        let mut phantom = 0;
        for _ in 0..50_000_000 {
            let byte = match rng.next() % 20 {
                0 => 0,
                _ => rng.next() as u8,
            };
            if decoder.push(byte).is_some() {
                phantom += 1;
            }
        }
        assert_eq!(phantom, 0, "random noise decoded as messages");
        for _ in 0..200_000 {
            let r = rng.next();
            let msg = Message::State(State {
                matrix: [r as u16, (r >> 16) as u16, (r >> 32) as u16],
                encoders: [(r >> 48) as i16, (rng.next()) as i16, (rng.next()) as i16, i16::MIN],
            });
            let mut out = [0; MAX_WIRE];
            let wire = encode(&msg, &mut out);
            let mut decoder = Decoder::default();
            let mut got = None;
            for &b in wire {
                got = decoder.push(b).or(got);
            }
            assert_eq!(got, Some(msg));
        }
    }
}
