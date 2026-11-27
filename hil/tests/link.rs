//! Link loopback tests. The MCU must be running `firmware/examples/link_echo.rs`,
//! which sends every valid frame straight back and reports bad ones with
//! `tag::TEST_ERROR`.
//!
//!   cargo test -p hil -- --ignored

use hil::link;
use protocol::{Error, MAX_PAYLOAD, MAX_WIRE, State, crc16, tag};
use rstest::rstest;

#[derive(Clone, Copy, Debug)]
enum Fill {
    Zeros,
    NonZero,
    Mixed,
}

fn payload(len: usize, fill: Fill) -> Vec<u8> {
    (0..len)
        .map(|i| match fill {
            Fill::Zeros => 0,
            Fill::NonZero => (i % 255) as u8 + 1,
            Fill::Mixed => (i * 7 % 5) as u8,
        })
        .collect()
}

/// Lengths around COBS's 254-byte block boundaries, plus the extremes.
#[rstest]
#[ignore = "needs the board running link_echo"]
fn echo_boundary_lengths(
    #[values(0, 1, 2, 252, 253, 254, 255, 256, 507, 508, 509, MAX_PAYLOAD)] len: usize,
    #[values(Fill::Zeros, Fill::NonZero, Fill::Mixed)] fill: Fill,
) {
    let mut link = link();
    let p = payload(len, fill);
    link.send(tag::MIDI, &p);
    assert_eq!(link.recv(), Ok((tag::MIDI, p)));
}

#[test]
#[ignore = "needs the board running link_echo"]
fn echo_random_frames() {
    let seed = std::env::var("LEDAW_SEED").map_or_else(
        |_| {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
            now.unwrap().as_nanos() as u64
        },
        |s| s.parse().unwrap(),
    );
    println!("seed {seed} (rerun with LEDAW_SEED={seed})");
    let mut rng = XorShift(seed | 1);
    let mut link = link();
    for i in 0..500 {
        let tag = rng.next() as u8;
        let len = rng.next() as usize % (MAX_PAYLOAD + 1);
        // Plenty of zeros so COBS has work to do.
        let p: Vec<u8> = (0..len)
            .map(|_| {
                if rng.next().is_multiple_of(4) {
                    0
                } else {
                    rng.next() as u8
                }
            })
            .collect();
        link.send(tag, &p);
        assert_eq!(link.recv(), Ok((tag, p)), "frame {i}, seed {seed}");
    }
}

#[test]
#[ignore = "needs the board running link_echo"]
fn back_to_back_frames() {
    let mut link = link();
    let mut stream = Vec::new();
    for i in 0..4u8 {
        let mut buf = [0u8; MAX_WIRE];
        let n = protocol::encode_frame(i, &[i, 0, i], &mut buf).unwrap();
        stream.extend_from_slice(&buf[..n]);
    }
    link.write_raw(&stream);
    for i in 0..4u8 {
        assert_eq!(link.recv(), Ok((i, vec![i, 0, i])));
    }
}

#[test]
#[ignore = "needs the board running link_echo"]
fn bad_crc_is_reported() {
    let mut link = link();
    let mut raw = vec![tag::MIDI, 0x90, 0x3c, 0x64];
    let wrong = crc16(&raw) ^ 0x0001;
    raw.extend(wrong.to_le_bytes());
    let mut wire = cobs::encode_vec(&raw);
    wire.push(0);
    link.write_raw(&wire);
    assert_eq!(
        link.recv(),
        Ok((tag::TEST_ERROR, vec![Error::BadCrc as u8]))
    );
}

#[test]
#[ignore = "needs the board running link_echo"]
fn recovers_after_oversized_garbage() {
    let mut link = link();
    let mut garbage = vec![0x55; MAX_WIRE + 100];
    garbage.push(0);
    link.write_raw(&garbage);
    assert_eq!(
        link.recv(),
        Ok((tag::TEST_ERROR, vec![Error::Overflow as u8]))
    );
    link.send(tag::MIDI, b"still alive");
    assert_eq!(link.recv(), Ok((tag::MIDI, b"still alive".to_vec())));
}

#[test]
#[ignore = "needs the board running link_echo"]
fn state_survives_the_wire() {
    let mut link = link();
    let s = State {
        seq: 200,
        matrix: [0x3FFF, 0x0000, 0x2001],
        buttons: 0b1_0101,
        enc: [0, 0xFFFF, 0x8000, 12345],
        joy: [0, 4095],
        midi_out_free: 0,
    };
    link.send(tag::STATE, &s.to_bytes());
    let (t, p) = link.recv().unwrap();
    assert_eq!(t, tag::STATE);
    assert_eq!(State::from_bytes(&p), Some(s));
}

struct XorShift(u64);

impl XorShift {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}
