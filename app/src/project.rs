use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::audio::AudioBuffer;
use crate::instrument::Instrument;
use crate::midi::{Frame, Note};
use crate::plugin::Plugin;

pub const MAX_TRACKS: usize = 8;
pub const MAX_PLUGINS: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Id(u64);

impl Id {
    pub fn unique() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

#[derive(Clone, PartialEq)]
pub struct Project {
    pub bpm: f32,
    pub tracks: Vec<Track>,
}

#[derive(Clone, PartialEq)]
pub struct Track {
    pub id: Id,
    pub source: TrackSource,
    pub plugins: Vec<PluginSlot>,
}

#[derive(Clone, PartialEq)]
pub enum TrackSource {
    Instrument {
        instrument: Instrument,
        clips: Vec<MidiClip>,
    },
    Audio {
        clips: Vec<AudioClip>,
    },
}

#[derive(Clone, PartialEq)]
pub struct PluginSlot {
    pub id: Id,
    pub plugin: Plugin,
}

#[derive(Clone, PartialEq, Debug)]
pub struct MidiClip {
    pub start: Frame,
    pub length: Frame,
    pub notes: Vec<Note>,
}

#[derive(Clone, Debug)]
pub struct AudioClip {
    pub(crate) start: Frame,
    pub(crate) audio: Arc<AudioBuffer>,
    pub(crate) source_frames: Option<Range<Frame>>,
}

impl PartialEq for AudioClip {
    fn eq(&self, other: &Self) -> bool {
        self.start == other.start
            && Arc::ptr_eq(&self.audio, &other.audio)
            && self.source_frames == other.source_frames
    }
}

impl Track {
    pub fn new(source: TrackSource) -> Self {
        Self {
            id: Id::unique(),
            source,
            plugins: Vec::new(),
        }
    }
}

impl AudioClip {
    pub(crate) fn sample_index(&self, frame: Frame, ratio: f32) -> usize {
        (self.source_frame(frame) as f32 * ratio) as usize
    }

    pub(crate) fn end(&self, sample_rate: f32) -> Frame {
        if let Some(span) = &self.source_frames {
            return self.start + (span.end - span.start);
        }
        self.start
            + (self.audio.samples.len() as f64 * sample_rate as f64 / self.audio.sample_rate as f64)
                .ceil() as Frame
    }

    pub(crate) fn source_frame(&self, frame: Frame) -> Frame {
        self.source_frames.as_ref().map_or(0, |span| span.start) + frame.saturating_sub(self.start)
    }

    pub fn new(start: Frame, audio: AudioBuffer) -> Self {
        Self {
            start,
            audio: Arc::new(audio),
            source_frames: None,
        }
    }
}
