//! Polyphonic synth with an owned `Osc -> Lpf -> Adsr` chain per voice.

pub mod juno;
pub mod sampler;

use raylib::prelude::*;

use crate::audio::{Context, Sample};
use crate::input::Input;
use crate::midi::Frame;
use crate::ui::Action;
use juno::{Juno, JunoState, JunoUi};
use sampler::{Sampler, SamplerState, SamplerUi};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoiceNote {
    Live(u8),
    Clip { pitch: u8, end: Frame },
}

impl VoiceNote {
    fn pitch(self) -> u8 {
        match self {
            Self::Live(pitch) | Self::Clip { pitch, .. } => pitch,
        }
    }
}

pub enum InstrumentKind {
    Juno,
    Sampler,
}

#[derive(Clone)]
pub enum Instrument {
    Juno(Juno, JunoUi),
    Sampler(Sampler, SamplerUi),
}

pub enum InstrumentState {
    Juno(JunoState),
    Sampler(SamplerState),
}

impl Instrument {
    pub fn new(kind: InstrumentKind) -> Self {
        match kind {
            InstrumentKind::Juno => Self::Juno(Juno::new(), JunoUi::new()),
            InstrumentKind::Sampler => Self::Sampler(Sampler::default(), SamplerUi::new()),
        }
    }

    pub fn new_state(&self) -> InstrumentState {
        match self {
            Self::Juno(juno, _) => InstrumentState::Juno(juno.new_state()),
            Self::Sampler(sampler, _) => InstrumentState::Sampler(sampler.new_state()),
        }
    }

    pub fn process(&self, state: &mut InstrumentState, ctx: &Context, out: &mut [Sample]) {
        match (self, state) {
            (Self::Juno(juno, _), InstrumentState::Juno(state)) => juno.process(state, ctx, out),
            (Self::Sampler(sampler, _), InstrumentState::Sampler(state)) => {
                sampler.process(state, ctx, out)
            }
            _ => unreachable!("an instrument's state is created from that instrument"),
        }
    }

    pub fn handle_input(&mut self, input: Input) -> Action {
        match self {
            Self::Juno(juno, ui) => ui.handle_input(juno, input),
            Self::Sampler(sampler, ui) => ui.handle_input(sampler, input),
        }
    }

    pub fn render<D: RaylibDraw>(&self, d: &mut D) {
        match self {
            Self::Juno(juno, ui) => ui.render(juno, d),
            Self::Sampler(sampler, ui) => ui.render(sampler, d),
        }
    }
}

impl InstrumentState {
    pub fn note_on(&mut self, note: VoiceNote) {
        match self {
            Self::Juno(x) => x.note_on(note),
            Self::Sampler(x) => x.note_on(note),
        }
    }

    pub fn release_notes(&mut self, release: impl Fn(VoiceNote) -> bool) {
        match self {
            Self::Juno(x) => x.release_notes(release),
            Self::Sampler(x) => x.release_notes(release),
        }
    }
}
