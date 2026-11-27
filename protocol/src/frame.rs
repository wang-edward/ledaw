//! Frames: `COBS(tag ‖ payload ‖ crc16_le(tag ‖ payload)) ‖ 0x00`.

use crate::Error;

pub const MAX_PAYLOAD: usize = 512;
/// tag + payload + crc
const MAX_RAW: usize = 1 + MAX_PAYLOAD + 2;
const MAX_ENCODED: usize = cobs::max_encoding_length(MAX_RAW);
/// Largest frame on the wire, including the 0x00 delimiter.
pub const MAX_WIRE: usize = MAX_ENCODED + 1;

/// CRC-16/CCITT-FALSE (poly 0x1021, init 0xFFFF).
pub fn crc16(data: &[u8]) -> u16 {
    let mut crc = 0xFFFFu16;
    for &byte in data {
        crc ^= u16::from(byte) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// Writes one complete frame (with delimiter) into `out`, returning its length.
pub fn encode_frame(tag: u8, payload: &[u8], out: &mut [u8]) -> Result<usize, Error> {
    if payload.len() > MAX_PAYLOAD {
        return Err(Error::Overflow);
    }
    let mut raw = [0u8; MAX_RAW];
    let len = 1 + payload.len();
    raw[0] = tag;
    raw[1..len].copy_from_slice(payload);
    let crc = crc16(&raw[..len]);
    raw[len..len + 2].copy_from_slice(&crc.to_le_bytes());

    let n = cobs::try_encode(&raw[..len + 2], out).map_err(|_| Error::Overflow)?;
    *out.get_mut(n).ok_or(Error::Overflow)? = 0;
    Ok(n + 1)
}

#[derive(Debug, PartialEq, Eq)]
pub struct Frame<'a> {
    pub tag: u8,
    pub payload: &'a [u8],
}

/// Turns a byte stream into frames. Feed it every received byte.
pub struct Decoder {
    encoded: [u8; MAX_ENCODED],
    len: usize,
    overflowed: bool,
    raw: [u8; MAX_RAW],
}

impl Default for Decoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Decoder {
    pub const fn new() -> Self {
        Self {
            encoded: [0; MAX_ENCODED],
            len: 0,
            overflowed: false,
            raw: [0; MAX_RAW],
        }
    }

    /// Returns `Some` when `byte` ends a frame (it was a 0x00).
    /// Repeated 0x00s are ignored.
    pub fn push(&mut self, byte: u8) -> Option<Result<Frame<'_>, Error>> {
        if byte != 0 {
            match self.encoded.get_mut(self.len) {
                Some(slot) => {
                    *slot = byte;
                    self.len += 1;
                }
                None => self.overflowed = true,
            }
            return None;
        }
        let len = core::mem::take(&mut self.len);
        if core::mem::take(&mut self.overflowed) {
            return Some(Err(Error::Overflow));
        }
        if len == 0 {
            return None;
        }
        Some(self.finish(len))
    }

    fn finish(&mut self, len: usize) -> Result<Frame<'_>, Error> {
        let n = cobs::decode(&self.encoded[..len], &mut self.raw).map_err(|_| Error::Cobs)?;
        if n < 3 {
            return Err(Error::TooShort);
        }
        let (body, crc) = self.raw[..n].split_at(n - 2);
        if crc16(body) != u16::from_le_bytes([crc[0], crc[1]]) {
            return Err(Error::BadCrc);
        }
        Ok(Frame {
            tag: body[0],
            payload: &body[1..],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wire(tag: u8, payload: &[u8]) -> Vec<u8> {
        let mut out = vec![0; MAX_WIRE];
        let n = encode_frame(tag, payload, &mut out).unwrap();
        out.truncate(n);
        out
    }

    /// Feeds bytes one at a time and collects whatever comes out.
    fn feed(dec: &mut Decoder, bytes: &[u8]) -> Vec<Result<(u8, Vec<u8>), Error>> {
        let mut out = Vec::new();
        for &b in bytes {
            if let Some(r) = dec.push(b) {
                out.push(r.map(|f| (f.tag, f.payload.to_vec())));
            }
        }
        out
    }

    #[test]
    fn crc_check_value() {
        // The published check value for CRC-16/CCITT-FALSE.
        assert_eq!(crc16(b"123456789"), 0x29B1);
    }

    #[test]
    fn known_frame_bytes() {
        // 02 90 3c 64 + crc 7d4b, COBS-encoded, then the delimiter.
        assert_eq!(
            wire(0x02, &[0x90, 0x3c, 0x64]),
            [0x07, 0x02, 0x90, 0x3c, 0x64, 0x4b, 0x7d, 0x00]
        );
    }

    #[test]
    fn delimiter_only_at_end() {
        for len in [0, 1, 253, 254, 255, MAX_PAYLOAD] {
            let w = wire(0, &vec![0; len]);
            assert_eq!(
                w.iter().position(|&b| b == 0),
                Some(w.len() - 1),
                "len {len}"
            );
        }
    }

    #[test]
    fn round_trip_every_length() {
        let mut dec = Decoder::new();
        for len in 0..=MAX_PAYLOAD {
            // Mix of zeros and non-zeros so COBS blocks of many sizes appear.
            let payload: Vec<u8> = (0..len).map(|i| (i * 7 % 5) as u8).collect();
            assert_eq!(
                feed(&mut dec, &wire(0x42, &payload)),
                [Ok((0x42, payload))],
                "len {len}"
            );
        }
    }

    #[test]
    fn several_frames_in_one_stream() {
        let mut stream = wire(1, b"a");
        stream.extend(wire(2, &[0, 0, 0]));
        stream.extend([0, 0]); // idle delimiters are ignored
        stream.extend(wire(3, b""));
        assert_eq!(
            feed(&mut Decoder::new(), &stream),
            [
                Ok((1, b"a".to_vec())),
                Ok((2, vec![0, 0, 0])),
                Ok((3, vec![]))
            ]
        );
    }

    #[test]
    fn resyncs_after_joining_mid_frame() {
        let mut stream = wire(1, b"lost")[3..].to_vec();
        stream.extend(wire(2, b"ok"));
        let out = feed(&mut Decoder::new(), &stream);
        assert!(out[0].is_err());
        assert_eq!(out[1], Ok((2, b"ok".to_vec())));
    }

    #[test]
    fn every_single_bit_flip_is_rejected() {
        let good = wire(crate::tag::MIDI, b"\x90\x3c\x64 note on");
        for i in 0..good.len() - 1 {
            for bit in 0..8 {
                let mut bad = good.clone();
                bad[i] ^= 1 << bit;
                for r in feed(&mut Decoder::new(), &bad) {
                    assert!(r.is_err(), "flip byte {i} bit {bit} accepted: {r:?}");
                }
            }
        }
    }

    #[test]
    fn oversized_frame_reports_overflow_then_recovers() {
        let mut stream = vec![0x55; MAX_WIRE + 10];
        stream.push(0);
        stream.extend(wire(1, b"ok"));
        assert_eq!(
            feed(&mut Decoder::new(), &stream),
            [Err(Error::Overflow), Ok((1, b"ok".to_vec()))]
        );
    }

    #[test]
    fn rejects_too_long_payload() {
        let mut out = vec![0; MAX_WIRE * 2];
        assert_eq!(
            encode_frame(1, &[0; MAX_PAYLOAD + 1], &mut out),
            Err(Error::Overflow)
        );
    }
}
