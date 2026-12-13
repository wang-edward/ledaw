//! Polyphonic synth with an owned `Osc -> Lpf -> Adsr` chain per voice.

pub mod juno;
pub mod sampler;

use raylib::prelude::*;

use crate::audio::{Context, Sample};
use crate::input::Input;
use crate::ui::Action;
use juno::{Juno, JunoState, JunoUi};
use sampler::{Sampler, SamplerState, SamplerUi};

#[derive(Clone, Copy, PartialEq)]
pub enum InstrumentKind {
    Juno,
    Sampler,
}

pub const LIST: [InstrumentKind; 2] = [InstrumentKind::Juno, InstrumentKind::Sampler];

impl InstrumentKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Juno => "juno",
            Self::Sampler => "sampler",
        }
    }
}

#[derive(Clone, PartialEq)]
pub enum Instrument {
    Juno(Juno),
    Sampler(Sampler),
}

pub enum InstrumentUi {
    Juno(JunoUi),
    Sampler(SamplerUi),
}

pub enum InstrumentState {
    Juno(JunoState),
    Sampler(SamplerState),
}

impl Instrument {
    pub fn new(kind: InstrumentKind) -> Self {
        match kind {
            InstrumentKind::Juno => Self::Juno(Juno::new()),
            InstrumentKind::Sampler => Self::Sampler(Sampler::default()),
        }
    }

    pub fn kind(&self) -> InstrumentKind {
        match self {
            Self::Juno(_) => InstrumentKind::Juno,
            Self::Sampler(_) => InstrumentKind::Sampler,
        }
    }

    pub fn new_state(&self) -> InstrumentState {
        match self {
            Self::Juno(juno) => InstrumentState::Juno(juno.new_state()),
            Self::Sampler(sampler) => InstrumentState::Sampler(sampler.new_state()),
        }
    }

    pub fn process(&self, state: &mut InstrumentState, ctx: &Context, out: &mut [Sample]) {
        match (self, state) {
            (Self::Juno(juno), InstrumentState::Juno(state)) => juno.process(state, ctx, out),
            (Self::Sampler(sampler), InstrumentState::Sampler(state)) => {
                sampler.process(state, ctx, out)
            }
            _ => unreachable!("an instrument's state is created from that instrument"),
        }
    }

    pub fn new_ui(&self) -> InstrumentUi {
        match self {
            Self::Juno(_) => InstrumentUi::Juno(JunoUi::new()),
            Self::Sampler(_) => InstrumentUi::Sampler(SamplerUi::new()),
        }
    }
}

impl InstrumentUi {
    pub fn handle_input(&mut self, instrument: &mut Instrument, input: Input) -> Action {
        match (self, instrument) {
            (Self::Juno(ui), Instrument::Juno(juno)) => ui.handle_input(juno, input),
            (Self::Sampler(ui), Instrument::Sampler(sampler)) => ui.handle_input(sampler, input),
            _ => Action::GoBack,
        }
    }

    pub fn render<D: RaylibDraw>(&self, instrument: &Instrument, d: &mut D) {
        match (self, instrument) {
            (Self::Juno(ui), Instrument::Juno(juno)) => ui.render(juno, d),
            (Self::Sampler(ui), Instrument::Sampler(sampler)) => ui.render(sampler, d),
            _ => {}
        }
    }
}

impl InstrumentState {
    pub fn note_on(&mut self, note: u8) {
        match self {
            Self::Juno(x) => x.note_on(note),
            Self::Sampler(x) => x.note_on(note),
        }
    }

    pub fn note_off(&mut self, note: u8) {
        match self {
            Self::Juno(x) => x.note_off(note),
            Self::Sampler(x) => x.note_off(note),
        }
    }

    pub fn all_notes_off(&mut self) {
        match self {
            Self::Juno(x) => x.all_notes_off(),
            Self::Sampler(x) => x.all_notes_off(),
        }
    }
}
