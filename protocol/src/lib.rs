#![no_std]

const STATE: u8 = 1;
const CRC: crc::Crc<u16> = crc::Crc::<u16>::new(&crc::CRC_16_IBM_3740);

pub const BAUD: u32 = 115_200;
// TODO #136 postcard
pub const MAX_WIRE: usize = cobs::max_encoding_length(1 + size_of::<State>() + 2) + 1;

#[derive(Debug, Default, PartialEq)]
pub struct State {
    pub matrix: [u16; 3],
}

#[derive(Debug, PartialEq)]
pub enum Message {
    State(State),
}

// TODO #136 postcard
pub fn encode<'a>(msg: &Message, out: &'a mut [u8; MAX_WIRE]) -> &'a [u8] {
    let Message::State(State { matrix }) = msg;
    let [[a0, a1], [b0, b1], [c0, c1]] = matrix.map(u16::to_le_bytes);
    let body = [STATE, a0, a1, b0, b1, c0, c1];
    let [lo, hi] = CRC.checksum(&body).to_le_bytes();
    let n = cobs::encode(&[STATE, a0, a1, b0, b1, c0, c1, lo, hi], out);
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
            0 => decode(&mut self.buf[..core::mem::take(&mut self.len)]),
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

// TODO #136 postcard
fn decode(buf: &mut [u8]) -> Option<Message> {
    let n = cobs::decode_in_place(buf).ok()?;
    match buf[..n] {
        [STATE, a0, a1, b0, b1, c0, c1, lo, hi]
            if CRC.checksum(&[STATE, a0, a1, b0, b1, c0, c1]).to_le_bytes() == [lo, hi] =>
        {
            Some(Message::State(State {
                matrix: [
                    u16::from_le_bytes([a0, a1]),
                    u16::from_le_bytes([b0, b1]),
                    u16::from_le_bytes([c0, c1]),
                ],
            }))
        }
        _ => None,
    }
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
