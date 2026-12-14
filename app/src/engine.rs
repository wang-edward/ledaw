use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Receiver;

use crate::audio::{Context, Sample};
use crate::instrument::{Instrument, InstrumentState};
use crate::midi::Frame;
use crate::plugin::PluginState;
use crate::project::{Id, Project, TrackSource};

pub enum Message {
    Project(Project),
    Play,
    Stop,
    Seek(Frame),
    NoteOn(Id, u8),
    NoteOff(Id, u8),
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum NoteEvent {
    Off(u8),
    On(u8, Frame),
}

struct TrackState {
    instrument: Option<InstrumentState>,
    buffer: Vec<Sample>,
}

pub struct Engine {
    ctx: Context,
    project: Project,
    tracks: HashMap<Id, TrackState>,
    plugins: HashMap<Id, PluginState>,
    playing: bool,
    playhead: Arc<AtomicU64>,
    messages: Receiver<Message>,
    note_events: Vec<(Frame, NoteEvent)>,
}

impl Engine {
    pub fn new(
        sample_rate: f32,
        project: Project,
        messages: Receiver<Message>,
        playhead: Arc<AtomicU64>,
    ) -> Self {
        let mut engine = Self {
            ctx: Context::new(sample_rate, project.bpm),
            project,
            tracks: HashMap::new(),
            plugins: HashMap::new(),
            playing: false,
            playhead,
            messages,
            note_events: Vec::new(),
        };
        engine.sync();
        engine
    }

    fn sync(&mut self) {
        for track in &self.project.tracks {
            let state = self.tracks.entry(track.id).or_insert_with(|| TrackState {
                instrument: match &track.source {
                    TrackSource::Instrument { instrument, .. } => Some(instrument.new_state()),
                    TrackSource::Audio { .. } => None,
                },
                buffer: Vec::new(),
            });
            if let TrackSource::Instrument { instrument, .. } = &track.source
                && !matches!(
                    (instrument, &state.instrument),
                    (Instrument::Juno(_), Some(InstrumentState::Juno(_)))
                        | (Instrument::Sampler(_), Some(InstrumentState::Sampler(_)))
                        | (Instrument::Drums(_), Some(InstrumentState::Drums(_)))
                        | (Instrument::Drummer(_), Some(InstrumentState::Drummer(_)))
                )
            {
                state.instrument = Some(instrument.new_state());
            }
            for slot in &track.plugins {
                self.plugins
                    .entry(slot.id)
                    .or_insert_with(|| slot.plugin.new_state());
            }
        }
        let tracks = &self.project.tracks;
        self.tracks
            .retain(|id, _| tracks.iter().any(|track| track.id == *id));
        self.plugins.retain(|id, _| {
            tracks
                .iter()
                .any(|track| track.plugins.iter().any(|slot| slot.id == *id))
        });
    }

    fn instrument(&mut self, track: Id) -> Option<&mut InstrumentState> {
        self.tracks
            .get_mut(&track)
            .and_then(|state| state.instrument.as_mut())
    }

    pub fn process_block(&mut self, out: &mut [Sample]) {
        let mut chase = false;
        while let Ok(message) = self.messages.try_recv() {
            match message {
                Message::Project(project) => {
                    self.ctx.bpm = project.bpm;
                    self.project = project;
                    self.sync();
                }
                Message::Play => {
                    self.playing = true;
                    chase = true;
                }
                Message::Stop => {
                    self.playing = false;
                    for state in self.tracks.values_mut() {
                        if let Some(instrument) = &mut state.instrument {
                            instrument.all_notes_off();
                        }
                    }
                }
                Message::Seek(frame) => {
                    self.playhead.store(frame, Ordering::Relaxed);
                    chase = true;
                }
                Message::NoteOn(track, note) => {
                    if let Some(instrument) = self.instrument(track) {
                        instrument.note_on(note, 0);
                    }
                }
                Message::NoteOff(track, note) => {
                    if let Some(instrument) = self.instrument(track) {
                        instrument.note_off(note);
                    }
                }
            }
        }

        let start = self.playhead.load(Ordering::Relaxed);
        let end = start + out.len() as u64;
        out.fill(0.0);

        for track in &self.project.tracks {
            let state = self
                .tracks
                .get_mut(&track.id)
                .expect("sync creates every track's state");
            // resize is not a big problem since expected # of allocs is constant
            if state.buffer.len() < out.len() {
                state.buffer.resize(out.len(), 0.0);
            }
            let buffer = &mut state.buffer[..out.len()];
            buffer.fill(0.0);

            match (&track.source, &mut state.instrument) {
                (TrackSource::Instrument { instrument, clips }, Some(instrument_state)) => {
                    self.note_events.clear();
                    if self.playing {
                        if chase {
                            instrument_state.all_notes_off();
                        }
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
                                if onset < end && (start <= onset || (chase && start < release)) {
                                    let at = onset.max(start);
                                    self.note_events.push((at, NoteEvent::Off(note.note)));
                                    self.note_events
                                        .push((at, NoteEvent::On(note.note, at - onset)));
                                }
                                if start <= release
                                    && release < end
                                    && !clips.iter().any(|other| {
                                        other.notes.iter().any(|n| {
                                            n.note == note.note
                                                && other.start + n.start < release
                                                && release < other.start + n.end.min(other.length)
                                        })
                                    })
                                {
                                    self.note_events.push((release, NoteEvent::Off(note.note)));
                                }
                            }
                        }
                        self.note_events.sort_unstable();
                    }
                    let mut from = 0;
                    for &(frame, event) in &self.note_events {
                        let at = (frame - start) as usize;
                        instrument.process(instrument_state, &self.ctx, &mut buffer[from..at]);
                        match event {
                            NoteEvent::Off(note) => instrument_state.note_off(note),
                            NoteEvent::On(note, offset) => instrument_state.note_on(note, offset),
                        }
                        from = at;
                    }
                    instrument.process(instrument_state, &self.ctx, &mut buffer[from..]);
                }
                (TrackSource::Audio { clips }, None) => {
                    if self.playing {
                        for clip in clips {
                            let ratio = clip.audio.sample_rate / self.ctx.sample_rate;
                            let clip_end = clip.end(self.ctx.sample_rate);
                            for (i, sample) in buffer.iter_mut().enumerate() {
                                let frame = start + i as Frame;
                                if frame < clip.start {
                                    continue;
                                }
                                if frame >= clip_end {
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
                }
                _ => unreachable!("a track's state is created from that track"),
            }

            for slot in &track.plugins {
                let state = self
                    .plugins
                    .get_mut(&slot.id)
                    .expect("sync creates every plugin's state");
                slot.plugin.process(state, &self.ctx, buffer);
            }
            for (out, sample) in out.iter_mut().zip(buffer.iter()) {
                *out += *sample;
            }
        }

        if self.playing {
            let _ =
                self.playhead
                    .compare_exchange(start, end, Ordering::Relaxed, Ordering::Relaxed);
        }
    }
}
