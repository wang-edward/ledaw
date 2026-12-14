use raylib::prelude::*;

use crate::audio::{Adsr, AdsrStage, Context, Lpf, LpfState, Osc, OscKind, Sample};
use crate::input::{Input, Key};
use crate::ui::Action;

const SYNTH_TUNING: f32 = 440.0;
const NUM_VOICES: usize = 8;

// TODO use note = Option<u8> instead
#[derive(Clone, Copy, PartialEq, Eq)]
enum NoteState {
    Off,
    On(u8),
}

struct Voice {
    osc: Osc,
    lpf: LpfState,
    adsr: Adsr,
    note_state: NoteState,
}

#[derive(Clone, PartialEq)]
pub struct June {
    pub cutoff: f32,
}

pub struct JuneState {
    voices: Vec<Voice>,
    next_idx: usize,
}

#[derive(Clone)]
pub struct JuneUi;

impl Voice {
    fn new(freq: f32) -> Self {
        Self {
            osc: Osc::new(freq, OscKind::Saw),
            lpf: LpfState::default(),
            adsr: Adsr::new(),
            note_state: NoteState::Off,
        }
    }

    fn next(&mut self, lpf: &Lpf, ctx: &Context) -> Sample {
        let sample = self.osc.next(ctx);
        let sample = lpf.process(&mut self.lpf, ctx, sample);
        self.adsr.process(ctx, sample)
    }

    fn set_note_on(&mut self, note: u8) {
        if self.adsr.stage == AdsrStage::Idle {
            self.lpf = LpfState::default();
        }
        self.note_state = NoteState::On(note);
        self.osc.reset_phase();
        self.osc.freq = note_to_freq(note);
        self.adsr.note_on();
    }

    fn set_note_off(&mut self, note: u8) {
        if let NoteState::On(on) = self.note_state
            && on == note
        {
            self.note_state = NoteState::Off;
            self.adsr.note_off();
        }
    }
}

impl June {
    pub fn new() -> Self {
        Self { cutoff: 5000.0 }
    }

    pub fn new_state(&self) -> JuneState {
        JuneState {
            voices: (0..NUM_VOICES).map(|_| Voice::new(0.0)).collect(),
            next_idx: 0,
        }
    }

    pub fn process(&self, state: &mut JuneState, ctx: &Context, out: &mut [Sample]) {
        out.fill(0.0);
        let mut lpf = Lpf::new();
        lpf.cutoff.set(self.cutoff);
        for v in &mut state.voices {
            if v.adsr.stage == AdsrStage::Idle {
                continue;
            }
            for sample in out.iter_mut() {
                *sample += v.next(&lpf, ctx);
            }
        }
    }
}

impl JuneState {
    fn find_free_voice(&mut self) -> Option<&mut Voice> {
        self.voices
            .iter_mut()
            .find(|v| v.note_state == NoteState::Off)
    }

    pub fn note_on(&mut self, note: u8) {
        if let Some(v) = self.find_free_voice() {
            v.set_note_on(note);
        } else {
            let idx = self.next_idx;
            self.next_idx = (self.next_idx + 1) % self.voices.len();
            self.voices[idx].set_note_on(note);
        }
    }

    pub fn note_off(&mut self, note: u8) {
        for v in &mut self.voices {
            v.set_note_off(note);
        }
    }

    pub fn all_notes_off(&mut self) {
        for v in &mut self.voices {
            if let NoteState::On(note) = v.note_state {
                v.set_note_off(note);
            }
        }
    }

    pub fn is_idle(&self) -> bool {
        self.voices.iter().all(|v| v.adsr.stage == AdsrStage::Idle)
    }
}

impl Default for June {
    fn default() -> Self {
        Self::new()
    }
}

impl JuneUi {
    pub fn new() -> Self {
        Self
    }

    pub fn handle_input(&mut self, _june: &mut June, input: Input) -> Action {
        match input {
            Input::Press {
                key: Key::Backspace,
                ..
            } => Action::GoBack,
            _ => Action::None,
        }
    }

    pub fn render<D: RaylibDraw>(&self, _june: &June, d: &mut D) {
        d.draw_text("JUNE", 0, 0, 5, Color::WHITE);
    }
}

impl Default for JuneUi {
    fn default() -> Self {
        Self::new()
    }
}

fn note_to_freq(note: u8) -> f32 {
    let semitone_offset = (note as i16 - 69) as f32;
    SYNTH_TUNING * (semitone_offset / 12.0).exp2()
}
