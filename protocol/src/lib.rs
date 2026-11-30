#![no_std]

const STATE: u8 = 1;
const CRC: crc::Crc<u16> = crc::Crc::<u16>::new(&crc::CRC_16_IBM_3740);

pub const MAX_WIRE: usize = cobs::max_encoding_length(3) + 1;

#[derive(Debug, PartialEq)]
pub struct State {}

#[derive(Debug, PartialEq)]
pub enum Message {
    State(State),
}

pub fn encode<'a>(msg: &Message, out: &'a mut [u8; MAX_WIRE]) -> &'a [u8] {
    let tag = match msg {
        Message::State(State {}) => STATE,
    };
    let [lo, hi] = CRC.checksum(&[tag]).to_le_bytes();
    let n = cobs::encode(&[tag, lo, hi], out);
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

fn decode(buf: &mut [u8]) -> Option<Message> {
    let n = cobs::decode_in_place(buf).ok()?;
    match buf[..n] {
        [STATE, lo, hi] if CRC.checksum(&[STATE]).to_le_bytes() == [lo, hi] => {
            Some(Message::State(State {}))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode_stream<'a>(bytes: impl IntoIterator<Item = &'a u8>) -> Option<Message> {
        let mut decoder = Decoder::default();
        bytes.into_iter().find_map(|&b| decoder.push(b))
    }

    #[test]
    fn round_trip() {
        let mut out = [0; MAX_WIRE];
        let wire = encode(&Message::State(State {}), &mut out);
        assert_eq!(decode_stream(wire), Some(Message::State(State {})));
    }

    #[test]
    fn skips_garbage() {
        let mut out = [0; MAX_WIRE];
        let wire = encode(&Message::State(State {}), &mut out);
        let garbage = [0x55; 2 * MAX_WIRE];
        let stream = garbage.iter().chain(&[0]).chain(wire);
        assert_eq!(decode_stream(stream), Some(Message::State(State {})));
    }

    #[test]
    fn rejects_corruption() {
        let mut out = [0; MAX_WIRE];
        let wire = encode(&Message::State(State {}), &mut out);
        for i in 0..wire.len() - 1 {
            let mut bad = [0; MAX_WIRE];
            bad[..wire.len()].copy_from_slice(wire);
            bad[i] ^= 0x01;
            assert_eq!(decode_stream(&bad[..wire.len()]), None, "byte {i}");
        }
    }
}
