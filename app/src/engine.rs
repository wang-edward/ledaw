//! The audio engine owns the timeline, tracks, synths, DSP plugins, and transport state.
//! It lives behind `Arc<Mutex<Engine>>`; the UI locks it to apply input and to read state
//! for rendering, and the cpal callback locks it to fill each audio block.
//!
use std::ops::Range;
use std::sync::Arc;

use crate::audio::{AudioBuffer, Context, Sample};
use crate::instrument::Instrument;
use crate::midi::{Frame, Note};

pub use crate::plugin::{LIST as PLUGIN_LIST, Plugin, PluginKind, PluginUi, create};

pub const MAX_TRACKS: usize = 8;
pub const MAX_PLUGINS: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum NoteEvent {
    Off(u8),
    On(u8),
}

pub struct Engine {
    ctx: Context,
    pub timeline: Timeline,
    pub playing: bool,
    pub recording: bool,

    note_events: Vec<(Frame, NoteEvent)>,
    held_notes: [Option<Frame>; 128],
    record_buffer: Vec<Note>,
    recording_track: Option<usize>,
    record_start: Frame,
    audio_record_sample_rate: f32,
    audio_record_buffer: Vec<Sample>,
    clipboard: Option<Clipboard>,
}

enum Clipboard {
    Midi(Vec<MidiClip>),
    Audio(Vec<AudioClip>),
}

pub struct Timeline {
    tracks: Vec<Track>,
    pub active_track: usize,
    pub playhead: u64,
}

pub struct Track {
    pub source: TrackSource,
    pub plugins: Vec<Plugin>,
    buffer: Vec<Sample>,
}

pub enum TrackSource {
    Instrument {
        instrument: Instrument,
        clips: Vec<MidiClip>,
    },
    Audio {
        clips: Vec<AudioClip>,
    },
}

#[derive(Clone)]
pub struct MidiClip {
    pub start: Frame,
    pub length: Frame,
    pub notes: Vec<Note>,
}

#[derive(Clone)]
pub struct AudioClip {
    pub(crate) start: Frame,
    pub(crate) audio: Arc<AudioBuffer>,
    source_frames: Option<Range<Frame>>,
}

impl Engine {
    pub fn new(sample_rate: f32, bpm: f32) -> Self {
        Self {
            ctx: Context::new(sample_rate, bpm),
            timeline: Timeline::new(),
            playing: false,
            recording: false,
            note_events: Vec::new(),
            held_notes: [None; 128],
            record_buffer: Vec::with_capacity(500), // preallocate 500 notes
            recording_track: None,
            record_start: 0,
            audio_record_sample_rate: sample_rate,
            audio_record_buffer: Vec::with_capacity((sample_rate * 60.0 * 3.0) as usize), // preallocate 3 minutes
            clipboard: None,
        }
    }

    pub fn sample_rate(&self) -> f32 {
        self.ctx.sample_rate
    }
    pub fn bpm(&self) -> f32 {
        self.ctx.bpm
    }
    pub fn track_count(&self) -> usize {
        self.timeline.tracks.len()
    }
    pub fn tracks(&self) -> &[Track] {
        &self.timeline.tracks
    }
    pub fn track(&self, i: usize) -> &Track {
        &self.timeline.tracks[i]
    }
    pub fn track_mut(&mut self, i: usize) -> &mut Track {
        &mut self.timeline.tracks[i]
    }
    pub fn add_track(&mut self, track: Track) -> bool {
        if self.timeline.tracks.len() < MAX_TRACKS {
            self.timeline.tracks.push(track);
            true
        } else {
            false
        }
    }

    pub(crate) fn cut(&mut self, cut: Range<Frame>, delete: bool) {
        let rate = self.sample_rate();
        match &mut self.timeline.tracks[self.timeline.active_track].source {
            TrackSource::Instrument { clips, .. } => {
                let copied = cut_clips(
                    clips,
                    cut,
                    delete,
                    |c| c.start..c.start + c.length,
                    |clip, span, start| {
                        let from = span.start - clip.start;
                        let length = span.end - span.start;
                        let mut notes = Vec::new();
                        for &note in &clip.notes {
                            let start = note.start.saturating_sub(from);
                            let end = note.end.saturating_sub(from).min(length);
                            if start < end {
                                notes.push(Note { start, end, ..note });
                            }
                        }
                        MidiClip {
                            start,
                            length,
                            notes,
                        }
                    },
                );
                if !copied.is_empty() {
                    self.clipboard = Some(Clipboard::Midi(copied));
                }
            }
            TrackSource::Audio { clips } => {
                let copied = cut_clips(
                    clips,
                    cut,
                    delete,
                    |c| c.start..c.end(rate),
                    |clip, span, start| AudioClip {
                        start,
                        audio: Arc::clone(&clip.audio),
                        source_frames: Some(
                            clip.source_frame(span.start)..clip.source_frame(span.end),
                        ),
                    },
                );
                if !copied.is_empty() {
                    self.clipboard = Some(Clipboard::Audio(copied));
                }
            }
        }
    }

    pub(crate) fn paste(&mut self, at: Frame) {
        match (
            &mut self.timeline.tracks[self.timeline.active_track].source,
            &self.clipboard,
        ) {
            (TrackSource::Instrument { clips, .. }, Some(Clipboard::Midi(copied))) => {
                clips.extend(copied.iter().map(|c| MidiClip {
                    start: at + c.start,
                    ..c.clone()
                }));
            }
            (TrackSource::Audio { clips }, Some(Clipboard::Audio(copied))) => {
                clips.extend(copied.iter().map(|c| AudioClip {
                    start: at + c.start,
                    ..c.clone()
                }));
            }
            _ => {}
        }
    }

    pub fn remove_track(&mut self, idx: usize) -> bool {
        if idx < self.timeline.tracks.len() && self.timeline.tracks.len() > 1 && !self.recording {
            self.timeline.tracks.remove(idx);
            if self.timeline.active_track >= self.timeline.tracks.len() {
                self.timeline.active_track = self.timeline.tracks.len() - 1;
            }
            true
        } else {
            false
        }
    }

    pub fn set_active_track(&mut self, idx: usize) {
        let n = self.timeline.tracks.len();
        self.timeline.active_track = if n > 0 { idx.min(n - 1) } else { 0 };
    }

    pub fn add_plugin(&mut self, track_idx: usize, plugin: Plugin) -> bool {
        self.timeline
            .tracks
            .get_mut(track_idx)
            .is_some_and(|track| track.add_plugin(plugin))
    }

    pub fn remove_plugin(&mut self, track_idx: usize, plugin_idx: usize) -> bool {
        self.timeline
            .tracks
            .get_mut(track_idx)
            .is_some_and(|track| track.remove_plugin(plugin_idx))
    }

    pub fn note_on(&mut self, note: u8) {
        let at = self.timeline.active_track;
        self.timeline.tracks[at].note_on(note);
        if self.recording && self.playing {
            self.held_notes[note as usize] = Some(self.timeline.playhead - self.record_start);
        }
    }

    pub fn note_off(&mut self, note: u8) {
        let at = self.timeline.active_track;
        self.timeline.tracks[at].note_off(note);
        if self.recording
            && self.playing
            && let Some(start) = self.held_notes[note as usize]
        {
            self.record_buffer.push(Note {
                start,
                end: self.timeline.playhead - self.record_start,
                note,
            });
            self.held_notes[note as usize] = None;
        }
    }

    pub fn is_recording_track(&self, track_idx: usize) -> bool {
        self.recording && self.recording_track == Some(track_idx)
    }

    pub fn recording_preview_audio(&self) -> (Frame, &[Sample], f32) {
        (
            self.record_start,
            &self.audio_record_buffer,
            self.audio_record_sample_rate,
        )
    }

    pub fn recording_preview_notes(&self) -> impl Iterator<Item = Note> + '_ {
        let held_notes = self
            .held_notes
            .iter()
            .enumerate()
            .filter_map(move |(note, start)| {
                start.map(|start| Note {
                    start,
                    end: self.timeline.playhead - self.record_start,
                    note: note as u8,
                })
            });
        self.record_buffer
            .iter()
            .copied()
            .chain(held_notes)
            .map(move |note| Note {
                start: note.start + self.record_start,
                end: note.end + self.record_start,
                note: note.note,
            })
    }

    /// Accept interleaved input frames from the audio-input callback.
    pub fn record_audio_input<T>(
        &mut self,
        input: &[T],
        channels: usize,
        sample_rate: f32,
        convert: impl Fn(&T) -> Sample,
    ) {
        let Some(track_idx) = self.recording_track else {
            return;
        };
        if !self.recording
            || !matches!(
                self.timeline.tracks[track_idx].source,
                TrackSource::Audio { .. }
            )
        {
            return;
        }

        self.audio_record_sample_rate = sample_rate;
        for frame in input.chunks(channels.max(1)) {
            self.audio_record_buffer
                .push(frame.iter().map(&convert).sum::<Sample>() / frame.len() as Sample);
        }
    }

    fn all_notes_off(&mut self) {
        for t in &mut self.timeline.tracks {
            t.all_notes_off();
        }
    }

    // --- transport (ported from main.zig op handlers) ---

    pub fn toggle_play(&mut self) {
        if self.recording {
            self.toggle_record();
        } else {
            self.all_notes_off();
            self.playing = !self.playing;
        }
    }

    pub fn reset(&mut self) {
        self.all_notes_off();
        self.set_playhead(0);
    }

    pub fn set_playhead(&mut self, frame: u64) {
        if self.recording && frame < self.timeline.playhead {
            self.toggle_record();
        }
        self.timeline.playhead = frame;
    }

    pub fn toggle_record(&mut self) {
        if self.recording {
            let track_idx = self.recording_track.take().unwrap();
            match &mut self.timeline.tracks[track_idx].source {
                TrackSource::Instrument { clips, .. } => {
                    let length = self.timeline.playhead - self.record_start;
                    for (pitch, held) in self.held_notes.iter().enumerate() {
                        if let Some(start) = *held {
                            self.record_buffer.push(Note {
                                start,
                                end: length,
                                note: pitch as u8,
                            });
                        }
                    }
                    if !self.record_buffer.is_empty() {
                        clips.push(MidiClip {
                            start: self.record_start,
                            length,
                            notes: std::mem::take(&mut self.record_buffer),
                        });
                    }
                }
                TrackSource::Audio { clips } if !self.audio_record_buffer.is_empty() => {
                    let samples = std::mem::replace(
                        &mut self.audio_record_buffer,
                        Vec::with_capacity((self.audio_record_sample_rate * 60.0 * 3.0) as usize),
                    );
                    clips.push(AudioClip::new(
                        self.record_start,
                        AudioBuffer {
                            samples,
                            sample_rate: self.audio_record_sample_rate,
                        },
                    ));
                }
                TrackSource::Audio { .. } => {}
            }
            self.held_notes = [None; 128];
            self.recording = false;
            self.all_notes_off();
            self.playing = false;
        } else {
            self.recording_track = Some(self.timeline.active_track);
            self.record_start = self.timeline.playhead;
            self.record_buffer.clear();
            self.audio_record_buffer.clear();
            if !self.playing {
                self.playing = true;
            }
            self.recording = true;
        }
    }

    /// Fill `out` (mono) with one block. Asserts finiteness in debug builds.
    /// This is block-accurate midi, not sample accurate.
    pub fn process_block(&mut self, out: &mut [Sample]) {
        let start = self.timeline.playhead;
        let end = start + out.len() as u64;
        out.fill(0.0);

        for t in &mut self.timeline.tracks {
            if self.playing
                && let TrackSource::Instrument { instrument, clips } = &mut t.source
            {
                self.note_events.clear();
                for clip in clips {
                    if clip.start >= end || clip.start + clip.length < start {
                        continue;
                    }
                    for note in &clip.notes {
                        if note.start >= note.end.min(clip.length) {
                            continue;
                        }
                        let onset = clip.start + note.start;
                        let release = clip.start + note.end.min(clip.length);
                        if start <= onset && onset < end {
                            self.note_events.push((onset, NoteEvent::On(note.note)));
                        }
                        if start <= release && release < end {
                            self.note_events.push((release, NoteEvent::Off(note.note)));
                        }
                    }
                }
                self.note_events.sort_unstable();
                for &(_, event) in &self.note_events {
                    match event {
                        NoteEvent::Off(note) => instrument.note_off(note),
                        NoteEvent::On(note) => instrument.note_on(note),
                    }
                }
            }
            t.process(&self.ctx, start, self.playing, out);
        }

        if self.playing {
            self.timeline.playhead = end;
        }
    }
}

impl Timeline {
    fn new() -> Self {
        let mut tracks = Vec::new();
        tracks.reserve_exact(MAX_TRACKS);
        Self {
            tracks,
            active_track: 0,
            playhead: 0,
        }
    }

    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    pub fn track(&self, i: usize) -> &Track {
        &self.tracks[i]
    }
}

impl Track {
    pub fn new(source: TrackSource) -> Self {
        let mut plugins = Vec::new();
        plugins.reserve_exact(MAX_PLUGINS); // never reallocs while audio holds the lock
        Self {
            source,
            plugins,
            buffer: Vec::new(),
        }
    }

    pub fn note_on(&mut self, note: u8) {
        if let TrackSource::Instrument { instrument, .. } = &mut self.source {
            instrument.note_on(note);
        }
    }
    pub fn note_off(&mut self, note: u8) {
        if let TrackSource::Instrument { instrument, .. } = &mut self.source {
            instrument.note_off(note);
        }
    }
    pub fn all_notes_off(&mut self) {
        if let TrackSource::Instrument { instrument, .. } = &mut self.source {
            instrument.all_notes_off();
        }
    }

    /// Process this track into its owned buffer, then mix it into `out`.
    pub fn process(&mut self, ctx: &Context, playhead: Frame, playing: bool, out: &mut [Sample]) {
        // resize is not a big problem since expected # of allocs is constant
        if self.buffer.len() < out.len() {
            self.buffer.resize(out.len(), 0.0);
        }
        let buffer = &mut self.buffer[..out.len()];
        buffer.fill(0.0);

        match &mut self.source {
            TrackSource::Instrument { instrument, .. } => {
                instrument.process(ctx, buffer);
            }
            TrackSource::Audio { clips } if playing => {
                let block_start = playhead;

                for clip in clips {
                    let ratio = clip.audio.sample_rate / ctx.sample_rate;
                    let end = clip.end(ctx.sample_rate);
                    for (i, sample) in buffer.iter_mut().enumerate() {
                        let frame = block_start + i as Frame;
                        if frame < clip.start {
                            continue;
                        }

                        if frame >= end {
                            break;
                        }
                        let src_idx = clip.sample_index(frame, ratio);

                        if src_idx >= clip.audio.samples.len() {
                            break;
                        }

                        *sample += clip.audio.samples[src_idx];
                    }
                }
            }
            TrackSource::Audio { .. } => {}
        }

        for p in &mut self.plugins {
            p.process(ctx, buffer);
        }
        for (out, sample) in out.iter_mut().zip(buffer) {
            *out += *sample;
        }
    }

    pub fn add_plugin(&mut self, p: Plugin) -> bool {
        if self.plugins.len() < MAX_PLUGINS {
            self.plugins.push(p);
            true
        } else {
            false
        }
    }

    pub fn remove_plugin(&mut self, idx: usize) -> bool {
        if idx < self.plugins.len() {
            self.plugins.remove(idx);
            true
        } else {
            false
        }
    }
}

fn cut_clips<T>(
    clips: &mut Vec<T>,
    cut: Range<Frame>,
    delete: bool,
    bounds: impl Fn(&T) -> Range<Frame>,
    section: impl Fn(&T, Range<Frame>, Frame) -> T,
) -> Vec<T> {
    let mut kept = Vec::with_capacity(clips.len());
    let mut copied = Vec::new();
    for clip in clips.drain(..) {
        let span = bounds(&clip);
        if span.end <= cut.start || span.start >= cut.end {
            kept.push(clip);
        } else {
            let overlap = span.start.max(cut.start)..span.end.min(cut.end);
            copied.push(section(&clip, overlap.clone(), overlap.start - cut.start));
            if delete {
                if span.start < cut.start {
                    kept.push(section(&clip, span.start..cut.start, span.start));
                }
                if cut.end < span.end {
                    kept.push(section(&clip, cut.end..span.end, cut.end));
                }
            } else {
                kept.push(clip);
            }
        }
    }
    *clips = kept;
    copied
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

    fn source_frame(&self, frame: Frame) -> Frame {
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
