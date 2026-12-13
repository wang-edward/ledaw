use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};

use crate::audio::{AudioBuffer, Sample};
use crate::engine::{Engine, Message};
use crate::midi::{Frame, Note};
use crate::project::{AudioClip, Id, MAX_TRACKS, MidiClip, Project, Track, TrackSource};

const UNDO_STEPS: usize = 32;

#[derive(Clone, Copy, PartialEq)]
pub enum Scope {
    Timeline,
    Track(Id),
    Instrument(Id),
    Plugin(Id, Id),
}

impl Scope {
    fn contains(self, other: Scope) -> bool {
        match (self, other) {
            (Scope::Timeline, _) => true,
            (Scope::Track(t), Scope::Track(u) | Scope::Instrument(u) | Scope::Plugin(u, _)) => {
                t == u
            }
            (Scope::Instrument(t), Scope::Instrument(u)) => t == u,
            (Scope::Plugin(_, p), Scope::Plugin(_, q)) => p == q,
            _ => false,
        }
    }
}

pub struct InputBuffer {
    pub samples: Vec<Sample>,
    pub sample_rate: f32,
}

pub struct Session {
    pub project: Project,
    history: Vec<(Project, Scope)>,
    current: usize,
    turning: Option<usize>,
    sample_rate: f32,
    pub playing: bool,
    pub recording: bool,
    pub active_track: usize,
    playhead: Arc<AtomicU64>,
    messages: Sender<Message>,
    input: Arc<Mutex<InputBuffer>>,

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

impl Session {
    pub fn new(project: Project, sample_rate: f32) -> (Self, Engine) {
        let (messages, receiver) = mpsc::channel();
        let playhead = Arc::new(AtomicU64::new(0));
        let engine = Engine::new(sample_rate, project.clone(), receiver, playhead.clone());
        let session = Self {
            history: vec![(project.clone(), Scope::Timeline)],
            current: 0,
            turning: None,
            project,
            sample_rate,
            playing: false,
            recording: false,
            active_track: 0,
            playhead,
            messages,
            input: Arc::new(Mutex::new(InputBuffer {
                samples: Vec::new(),
                sample_rate,
            })),
            held_notes: [None; 128],
            record_buffer: Vec::with_capacity(500), // preallocate 500 notes
            recording_track: None,
            record_start: 0,
            audio_record_sample_rate: sample_rate,
            audio_record_buffer: Vec::with_capacity((sample_rate * 60.0 * 3.0) as usize), // preallocate 3 minutes
            clipboard: None,
        };
        (session, engine)
    }

    pub fn input(&self) -> Arc<Mutex<InputBuffer>> {
        self.input.clone()
    }

    pub fn publish(&mut self, scope: Scope, turning: Option<usize>) {
        if self.project != self.history[self.current].0 {
            self.history.truncate(self.current + 1);
            let merge = turning.is_some() && turning == self.turning;
            if merge && self.project == self.history[self.current - 1].0 {
                self.history.pop();
                self.current -= 1;
                self.turning = None;
            } else if merge {
                self.history[self.current] = (self.project.clone(), scope);
            } else {
                self.history.push((self.project.clone(), scope));
                if self.history.len() > UNDO_STEPS + 1 {
                    self.history.remove(0);
                }
                self.current = self.history.len() - 1;
                self.turning = turning;
            }
            self.send(Message::Project(self.project.clone()));
        } else if turning != self.turning {
            self.turning = None;
        }
    }

    pub fn undo(&mut self, scope: Scope) {
        if !self.playing && self.current > 0 && scope.contains(self.history[self.current].1) {
            self.current -= 1;
            self.restore();
        }
    }

    pub fn redo(&mut self, scope: Scope) {
        if !self.playing
            && self.current + 1 < self.history.len()
            && scope.contains(self.history[self.current + 1].1)
        {
            self.current += 1;
            self.restore();
        }
    }

    fn restore(&mut self) {
        self.project = self.history[self.current].0.clone();
        self.turning = None;
        self.set_active_track(self.active_track);
        self.send(Message::Project(self.project.clone()));
    }

    fn send(&self, message: Message) {
        self.messages
            .send(message)
            .expect("the engine outlives the session");
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }
    pub fn bpm(&self) -> f32 {
        self.project.bpm
    }
    pub fn playhead(&self) -> Frame {
        self.playhead.load(Ordering::Relaxed)
    }
    pub fn track_count(&self) -> usize {
        self.project.tracks.len()
    }
    pub fn tracks(&self) -> &[Track] {
        &self.project.tracks
    }
    pub fn track(&self, i: usize) -> &Track {
        &self.project.tracks[i]
    }
    pub fn track_mut(&mut self, i: usize) -> &mut Track {
        &mut self.project.tracks[i]
    }
    pub fn add_track(&mut self, track: Track) {
        if self.project.tracks.len() < MAX_TRACKS {
            self.project.tracks.push(track);
        }
    }

    pub(crate) fn cut(&mut self, cut: Range<Frame>, delete: bool) {
        let rate = self.sample_rate();
        match &mut self.project.tracks[self.active_track].source {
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
            &mut self.project.tracks[self.active_track].source,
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

    pub fn remove_track(&mut self, idx: usize) {
        if idx < self.project.tracks.len() && self.project.tracks.len() > 1 && !self.recording {
            self.project.tracks.remove(idx);
            if self.active_track >= self.project.tracks.len() {
                self.active_track = self.project.tracks.len() - 1;
            }
        }
    }

    pub fn set_active_track(&mut self, idx: usize) {
        let n = self.project.tracks.len();
        self.active_track = if n > 0 { idx.min(n - 1) } else { 0 };
    }

    pub fn note_on(&mut self, note: u8) {
        self.send(Message::NoteOn(
            self.project.tracks[self.active_track].id,
            note,
        ));
        if self.recording && self.playing {
            self.held_notes[note as usize] =
                Some(self.playhead().saturating_sub(self.record_start));
        }
    }

    pub fn note_off(&mut self, note: u8) {
        self.send(Message::NoteOff(
            self.project.tracks[self.active_track].id,
            note,
        ));
        if self.recording
            && self.playing
            && let Some(start) = self.held_notes[note as usize]
        {
            self.record_buffer.push(Note {
                start,
                end: self.playhead().saturating_sub(self.record_start),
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
                    end: self.playhead().saturating_sub(self.record_start),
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

    pub fn take_input(&mut self) {
        let mut input = self.input.lock().unwrap();
        let recording_audio = self.recording
            && self.recording_track.is_some_and(|track| {
                matches!(self.project.tracks[track].source, TrackSource::Audio { .. })
            });
        match recording_audio {
            true => {
                self.audio_record_sample_rate = input.sample_rate;
                self.audio_record_buffer.append(&mut input.samples);
            }
            false => input.samples.clear(),
        }
    }

    pub fn toggle_play(&mut self) {
        if self.recording {
            self.toggle_record();
        } else {
            self.playing = !self.playing;
            self.send(match self.playing {
                true => Message::Play,
                false => Message::Stop,
            });
        }
    }

    pub fn set_playhead(&mut self, frame: u64) {
        if self.recording && frame < self.playhead() {
            self.toggle_record();
        }
        self.playhead.store(frame, Ordering::Relaxed);
        self.send(Message::Seek(frame));
    }

    pub fn toggle_record(&mut self) {
        self.take_input();
        if self.recording {
            let track_idx = self.recording_track.take().unwrap();
            let length = self.playhead().saturating_sub(self.record_start);
            match &mut self.project.tracks[track_idx].source {
                TrackSource::Instrument { clips, .. } => {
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
                    clips.push(AudioClip::new(
                        self.record_start,
                        AudioBuffer {
                            samples: std::mem::replace(
                                &mut self.audio_record_buffer,
                                Vec::with_capacity(
                                    (self.audio_record_sample_rate * 60.0 * 3.0) as usize,
                                ),
                            ),
                            sample_rate: self.audio_record_sample_rate,
                        },
                    ));
                }
                TrackSource::Audio { .. } => {}
            }
            self.held_notes = [None; 128];
            self.recording = false;
            self.playing = false;
            self.send(Message::Stop);
        } else {
            self.recording_track = Some(self.active_track);
            self.record_start = self.playhead();
            self.record_buffer.clear();
            self.audio_record_buffer.clear();
            if !self.playing {
                self.playing = true;
                self.send(Message::Play);
            }
            self.recording = true;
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
