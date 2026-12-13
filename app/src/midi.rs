//! Port of `midi.zig`.

pub type Frame = u64;

#[derive(Clone, Copy, PartialEq, Debug)]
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
