pub mod drummer;
pub mod drums;
pub mod juno;
pub mod sampler;

use raylib::prelude::*;

use crate::audio::{Context, Sample};
use crate::input::Input;
use crate::midi::Frame;
use crate::ui::Action;
use drummer::{Drummer, DrummerState, DrummerUi};
use drums::{Drums, DrumsState, DrumsUi};
use juno::{Juno, JunoState, JunoUi};
use sampler::{Sampler, SamplerState, SamplerUi};

#[derive(Clone, Copy, PartialEq)]
pub enum InstrumentKind {
    Juno,
    Sampler,
    Drums,
    Drummer,
}

pub const LIST: [InstrumentKind; 4] = [
    InstrumentKind::Juno,
    InstrumentKind::Sampler,
    InstrumentKind::Drums,
    InstrumentKind::Drummer,
];

impl InstrumentKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Juno => "juno",
            Self::Sampler => "sampler",
            Self::Drums => "drums",
            Self::Drummer => "drummer",
        }
    }
}

#[derive(Clone, PartialEq)]
pub enum Instrument {
    Juno(Juno),
    Sampler(Sampler),
    Drums(Drums),
    Drummer(Drummer),
}

pub enum InstrumentUi {
    Juno(JunoUi),
    Sampler(SamplerUi),
    Drums(DrumsUi),
    Drummer(DrummerUi),
}

pub enum InstrumentState {
    Juno(JunoState),
    Sampler(SamplerState),
    Drums(DrumsState),
    Drummer(DrummerState),
}

impl Instrument {
    pub fn new(kind: InstrumentKind) -> Self {
        match kind {
            InstrumentKind::Juno => Self::Juno(Juno::new()),
            InstrumentKind::Sampler => Self::Sampler(Sampler::default()),
            InstrumentKind::Drums => Self::Drums(Drums::default()),
            InstrumentKind::Drummer => Self::Drummer(Drummer::default()),
        }
    }

    pub fn kind(&self) -> InstrumentKind {
        match self {
            Self::Juno(_) => InstrumentKind::Juno,
            Self::Sampler(_) => InstrumentKind::Sampler,
            Self::Drums(_) => InstrumentKind::Drums,
            Self::Drummer(_) => InstrumentKind::Drummer,
        }
    }

    pub fn new_state(&self) -> InstrumentState {
        match self {
            Self::Juno(juno) => InstrumentState::Juno(juno.new_state()),
            Self::Sampler(sampler) => InstrumentState::Sampler(sampler.new_state()),
            Self::Drums(drums) => InstrumentState::Drums(drums.new_state()),
            Self::Drummer(drummer) => InstrumentState::Drummer(drummer.new_state()),
        }
    }

    pub fn process(&self, state: &mut InstrumentState, ctx: &Context, out: &mut [Sample]) {
        match (self, state) {
            (Self::Juno(juno), InstrumentState::Juno(state)) => juno.process(state, ctx, out),
            (Self::Sampler(sampler), InstrumentState::Sampler(state)) => {
                sampler.process(state, ctx, out)
            }
            (Self::Drums(drums), InstrumentState::Drums(state)) => drums.process(state, ctx, out),
            (Self::Drummer(drummer), InstrumentState::Drummer(state)) => {
                drummer.process(state, ctx, out)
            }
            _ => unreachable!("an instrument's state is created from that instrument"),
        }
    }

    pub fn new_ui(&self) -> InstrumentUi {
        match self {
            Self::Juno(_) => InstrumentUi::Juno(JunoUi::new()),
            Self::Sampler(_) => InstrumentUi::Sampler(SamplerUi::new()),
            Self::Drums(_) => InstrumentUi::Drums(DrumsUi::new()),
            Self::Drummer(_) => InstrumentUi::Drummer(DrummerUi::new()),
        }
    }
}

impl InstrumentUi {
    pub fn handle_input(&mut self, instrument: &mut Instrument, input: Input) -> Action {
        match (self, instrument) {
            (Self::Juno(ui), Instrument::Juno(juno)) => ui.handle_input(juno, input),
            (Self::Sampler(ui), Instrument::Sampler(sampler)) => ui.handle_input(sampler, input),
            (Self::Drums(ui), Instrument::Drums(drums)) => ui.handle_input(drums, input),
            (Self::Drummer(ui), Instrument::Drummer(drummer)) => ui.handle_input(drummer, input),
            _ => Action::GoBack,
        }
    }

    pub fn render<D: RaylibDraw>(&self, instrument: &Instrument, d: &mut D) {
        match (self, instrument) {
            (Self::Juno(ui), Instrument::Juno(juno)) => ui.render(juno, d),
            (Self::Sampler(ui), Instrument::Sampler(sampler)) => ui.render(sampler, d),
            (Self::Drums(ui), Instrument::Drums(drums)) => ui.render(drums, d),
            (Self::Drummer(ui), Instrument::Drummer(drummer)) => ui.render(drummer, d),
            _ => {}
        }
    }
}

impl InstrumentState {
    pub fn note_on(&mut self, note: u8, offset: Frame) {
        match self {
            Self::Juno(x) => x.note_on(note),
            Self::Sampler(x) => x.note_on(note, offset),
            Self::Drums(x) => x.note_on(note, offset),
            Self::Drummer(x) => x.note_on(note, offset),
        }
    }

    pub fn note_off(&mut self, note: u8) {
        match self {
            Self::Juno(x) => x.note_off(note),
            Self::Sampler(x) => x.note_off(note),
            Self::Drums(x) => x.note_off(note),
            Self::Drummer(x) => x.note_off(note),
        }
    }

    pub fn all_notes_off(&mut self) {
        match self {
            Self::Juno(x) => x.all_notes_off(),
            Self::Sampler(x) => x.all_notes_off(),
            Self::Drums(x) => x.all_notes_off(),
            Self::Drummer(x) => x.all_notes_off(),
        }
    }
}
