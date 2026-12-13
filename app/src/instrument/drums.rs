use std::path::PathBuf;
use std::sync::Arc;

use raylib::prelude::*;

use crate::audio::{AudioBuffer, Context, Sample};
use crate::input::{Input, Key};
use crate::instrument::sampler::sample_files;
use crate::interface::draw_list;
use crate::midi::Frame;
use crate::ui::Action;

const NUM_VOICES: usize = 8;
const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

#[derive(Clone, PartialEq)]
pub struct Pad {
    name: String,
    sample: Arc<AudioBuffer>,
}

#[derive(Clone, PartialEq)]
pub struct Drums {
    pads: Box<[Pad; 12]>,
}

pub struct DrumsState {
    voices: Vec<Voice>,
}

struct Voice {
    pad: Option<usize>,
    elapsed: f32,
}

impl Drums {
    pub fn new_state(&self) -> DrumsState {
        DrumsState {
            voices: (0..NUM_VOICES)
                .map(|_| Voice {
                    pad: None,
                    elapsed: 0.0,
                })
                .collect(),
        }
    }

    pub fn process(&self, state: &mut DrumsState, ctx: &Context, out: &mut [Sample]) {
        for o in out.iter_mut() {
            *o = 0.0;
            for v in &mut state.voices {
                let Some(pad) = v.pad else { continue };
                let sample = &self.pads[pad].sample;
                match sample.read(v.elapsed * sample.sample_rate / ctx.sample_rate) {
                    Some(s) => {
                        *o += s;
                        v.elapsed += 1.0;
                    }
                    None => v.pad = None,
                }
            }
        }
    }
}

impl DrumsState {
    pub fn note_on(&mut self, note: u8, offset: Frame) {
        let age = |v: &Voice| match v.pad {
            None => f32::INFINITY,
            Some(_) => v.elapsed,
        };
        let v = self
            .voices
            .iter_mut()
            .max_by(|a, b| age(a).total_cmp(&age(b)))
            .expect("NUM_VOICES > 0");
        v.pad = Some(note as usize % 12);
        v.elapsed = offset as f32;
    }

    pub fn note_off(&mut self, _note: u8) {}

    pub fn all_notes_off(&mut self) {
        for v in &mut self.voices {
            v.pad = None;
        }
    }
}

impl Default for Drums {
    fn default() -> Self {
        let kit: [(&str, &[u8]); 12] = [
            (
                "kick",
                include_bytes!("../../assets/samples/unruly-01-kick.wav"),
            ),
            (
                "kick dirty",
                include_bytes!("../../assets/samples/unruly-02-kick-dirty.wav"),
            ),
            (
                "snare 14",
                include_bytes!("../../assets/samples/unruly-03-snare-14.wav"),
            ),
            (
                "snare 22",
                include_bytes!("../../assets/samples/unruly-04-snare-22.wav"),
            ),
            (
                "rimshot",
                include_bytes!("../../assets/samples/unruly-05-rimshot-14.wav"),
            ),
            (
                "side stick",
                include_bytes!("../../assets/samples/unruly-06-side-stick.wav"),
            ),
            (
                "closed hat",
                include_bytes!("../../assets/samples/unruly-07-closed-hat.wav"),
            ),
            (
                "open hat",
                include_bytes!("../../assets/samples/unruly-08-open-hat.wav"),
            ),
            (
                "high tom",
                include_bytes!("../../assets/samples/unruly-09-high-tom-13.wav"),
            ),
            (
                "low tom",
                include_bytes!("../../assets/samples/unruly-10-low-tom-22.wav"),
            ),
            (
                "ride",
                include_bytes!("../../assets/samples/unruly-11-ride.wav"),
            ),
            (
                "crash",
                include_bytes!("../../assets/samples/unruly-12-crash.wav"),
            ),
        ];
        Self {
            pads: Box::new(kit.map(|(name, bytes)| Pad {
                name: name.to_string(),
                sample: Arc::new(AudioBuffer::decode_wav(bytes)),
            })),
        }
    }
}

enum DrumsScreen {
    Pads,
    Files,
}

pub struct DrumsUi {
    screen: DrumsScreen,
    pad: usize,
    files: Vec<PathBuf>,
    file: usize,
}

impl DrumsUi {
    pub fn new() -> Self {
        Self {
            screen: DrumsScreen::Pads,
            pad: 0,
            files: sample_files(),
            file: 0,
        }
    }

    pub fn handle_input(&mut self, drums: &mut Drums, input: Input) -> Action {
        match (&self.screen, input) {
            (DrumsScreen::Pads, Input::Press { key, .. }) => match key {
                Key::Backspace => return Action::GoBack,
                Key::K if self.pad > 0 => self.pad -= 1,
                Key::J if self.pad + 1 < drums.pads.len() => self.pad += 1,
                Key::Enter => self.screen = DrumsScreen::Files,
                _ => {}
            },
            (DrumsScreen::Files, Input::Press { key, .. }) => match key {
                Key::Backspace => self.screen = DrumsScreen::Pads,
                Key::K if self.file > 0 => self.file -= 1,
                Key::J if self.file + 1 < self.files.len() => self.file += 1,
                Key::Enter if !self.files.is_empty() => {
                    let path = &self.files[self.file];
                    if let Ok(sample) = AudioBuffer::load_wav(path) {
                        drums.pads[self.pad] = Pad {
                            name: path.file_stem().unwrap().to_string_lossy().into_owned(),
                            sample: Arc::new(sample),
                        };
                        self.screen = DrumsScreen::Pads;
                    }
                }
                _ => {}
            },
            _ => {}
        }
        Action::None
    }

    pub fn render<D: RaylibDraw>(&self, drums: &Drums, d: &mut D) {
        match self.screen {
            DrumsScreen::Pads => draw_list(
                d,
                NOTE_NAMES
                    .iter()
                    .zip(drums.pads.iter())
                    .map(|(note, pad)| format!("{note} {}", pad.name)),
                self.pad,
            ),
            DrumsScreen::Files => draw_list(
                d,
                self.files
                    .iter()
                    .map(|path| path.file_name().unwrap().to_string_lossy()),
                self.file,
            ),
        }
    }
}

impl Default for DrumsUi {
    fn default() -> Self {
        Self::new()
    }
}
