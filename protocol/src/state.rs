/// MCU -> Pi snapshot of every control, sent with [`tag::STATE`](crate::tag::STATE).
///
/// Fixed little-endian layout, no padding:
///
/// | bytes | field |
/// |---|---|
/// | 0 | `seq` |
/// | 1..7 | `matrix[0..3]` |
/// | 7 | `buttons` |
/// | 8..16 | `enc[0..4]` |
/// | 16..20 | `joy[0..2]` |
/// | 20 | `midi_out_free` |
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// Wraps; gaps mean dropped frames.
    pub seq: u8,
    /// Raw row bitmaps (bit = column). The Pi owns the key map.
    pub matrix: [u16; 3],
    /// bit0-3 encoder switches, bit4 joystick switch.
    pub buttons: u8,
    /// Wrapping quadrature counts (raw transitions). Use `wrapping_sub` for deltas.
    pub enc: [u16; 4],
    /// Raw 12-bit ADC x, y.
    pub joy: [u16; 2],
    /// Free bytes in the MCU's MIDI-out buffer. The Pi must not send more.
    pub midi_out_free: u8,
}

impl State {
    pub const SIZE: usize = 21;

    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut b = [0u8; Self::SIZE];
        b[0] = self.seq;
        put_u16s(&mut b[1..7], &self.matrix);
        b[7] = self.buttons;
        put_u16s(&mut b[8..16], &self.enc);
        put_u16s(&mut b[16..20], &self.joy);
        b[20] = self.midi_out_free;
        b
    }

    pub fn from_bytes(b: &[u8]) -> Option<Self> {
        let b: &[u8; Self::SIZE] = b.try_into().ok()?;
        Some(Self {
            seq: b[0],
            matrix: get_u16s(&b[1..7]),
            buttons: b[7],
            enc: get_u16s(&b[8..16]),
            joy: get_u16s(&b[16..20]),
            midi_out_free: b[20],
        })
    }
}

fn put_u16s(out: &mut [u8], values: &[u16]) {
    for (chunk, v) in out.chunks_exact_mut(2).zip(values) {
        chunk.copy_from_slice(&v.to_le_bytes());
    }
}

fn get_u16s<const N: usize>(b: &[u8]) -> [u16; N] {
    core::array::from_fn(|i| u16::from_le_bytes([b[2 * i], b[2 * i + 1]]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout() {
        let s = State {
            seq: 7,
            matrix: [0x0001, 0x8000, 0x1234],
            buttons: 0x11,
            enc: [0, 1, 0xFFFF, 0x8000],
            joy: [2048, 4095],
            midi_out_free: 32,
        };
        let b = s.to_bytes();
        assert_eq!(
            b,
            [
                7, 0x01, 0x00, 0x00, 0x80, 0x34, 0x12, 0x11, 0, 0, 1, 0, 0xFF, 0xFF, 0x00, 0x80,
                0x00, 0x08, 0xFF, 0x0F, 32
            ]
        );
        assert_eq!(State::from_bytes(&b), Some(s));
    }

    #[test]
    fn wrong_length_is_rejected() {
        assert_eq!(State::from_bytes(&[0; State::SIZE - 1]), None);
        assert_eq!(State::from_bytes(&[0; State::SIZE + 1]), None);
    }
}
