//! Port of `midi.zig`.

use crate::input::Key;

pub type Frame = u64;

#[derive(Clone, Copy, Debug)]
pub struct Note {
    pub start: Frame,
    pub end: Frame,
    pub note: u8,
}

pub fn beats_to_frames(beats: f32, tempo: f32, sample_rate: f32) -> Frame {
    ((60.0 / tempo) * sample_rate * beats) as Frame
}

pub fn frames_to_beats(frames: Frame, tempo: f32, sample_rate: f32) -> f32 {
    frames as f32 / (sample_rate * 60.0 / tempo)
}

/// QWERTY -> MIDI note (one octave + black keys), mirrors `midi.keyToMidi`.
pub fn key_to_midi(key: Key) -> Option<u8> {
    use Key::*;
    Some(match key {
        A => 48,
        W => 49,
        S => 50,
        E => 51,
        D => 52,
        Z => 53,
        R => 54,
        X => 55,
        Y => 56,
        Space => 57,
        G => 58,
        V => 59,
        B => 60,
        M => 61,
        N => 62,
        U => 63,
        H => 64,
        J => 65,
        I => 66,
        K => 67,
        O => 68,
        L => 69,
        P => 70,
        Enter => 71,
        _ => return None,
    })
}
