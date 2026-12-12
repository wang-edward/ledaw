//! Polyphonic synth with an owned `Osc -> Lpf -> Adsr` chain per voice.

use raylib::prelude::*;

use crate::audio::{Adsr, AdsrStage, Context, Lpf, LpfState, Osc, OscKind, Sample};
use crate::input::{Input, Key};
use crate::instrument::VoiceNote;
use crate::ui::Action;

const SYNTH_TUNING: f32 = 440.0;
const NUM_VOICES: usize = 16;

struct Voice {
    osc: Osc,
    lpf: LpfState,
    adsr: Adsr,
    note: Option<VoiceNote>,
}

#[derive(Clone)]
pub struct Juno {
    pub cutoff: f32,
}

pub struct JunoState {
    voices: Vec<Voice>,
    next_idx: usize,
}

#[derive(Clone)]
pub struct JunoUi;

impl Voice {
    fn new(freq: f32) -> Self {
        Self {
            osc: Osc::new(freq, OscKind::Saw),
            lpf: LpfState::default(),
            adsr: Adsr::new(),
            note: None,
        }
    }

    fn next(&mut self, lpf: &Lpf, ctx: &Context) -> Sample {
        let sample = self.osc.next(ctx);
        let sample = lpf.process(&mut self.lpf, ctx, sample);
        self.adsr.process(ctx, sample)
    }

    fn set_note_on(&mut self, note: VoiceNote) {
        self.note = Some(note);
        self.osc.reset_phase();
        self.osc.freq = note_to_freq(note.pitch());
        self.adsr.note_on();
    }
}

impl Juno {
    pub fn new() -> Self {
        Self { cutoff: 5000.0 }
    }

    pub fn new_state(&self) -> JunoState {
        JunoState {
            voices: (0..NUM_VOICES).map(|_| Voice::new(0.0)).collect(),
            next_idx: 0,
        }
    }

    /// Sum all voices into `out`.
    pub fn process(&self, state: &mut JunoState, ctx: &Context, out: &mut [Sample]) {
        out.fill(0.0);
        let mut lpf = Lpf::new();
        lpf.cutoff.set(self.cutoff);
        for v in &mut state.voices {
            for sample in out.iter_mut() {
                *sample += v.next(&lpf, ctx);
            }
        }
    }
}

impl JunoState {
    pub fn note_on(&mut self, note: VoiceNote) {
        if let Some(v) = self.voices.iter_mut().find(|v| v.note.is_none()) {
            v.set_note_on(note);
        } else {
            let idx = self.next_idx;
            self.next_idx = (self.next_idx + 1) % self.voices.len();
            self.voices[idx].set_note_on(note);
        }
    }

    pub fn release_notes(&mut self, release: impl Fn(VoiceNote) -> bool) {
        for v in &mut self.voices {
            if v.note.is_some_and(&release) {
                v.note = None;
                v.adsr.note_off();
            }
        }
    }

    /// True if every voice has fully released (used by tests/diagnostics).
    pub fn is_idle(&self) -> bool {
        self.voices.iter().all(|v| v.adsr.stage == AdsrStage::Idle)
    }
}

impl Default for Juno {
    fn default() -> Self {
        Self::new()
    }
}

impl JunoUi {
    pub fn new() -> Self {
        Self
    }

    pub fn handle_input(&mut self, _juno: &mut Juno, input: Input) -> Action {
        match input {
            Input::Press {
                key: Key::Backspace,
                ..
            } => Action::GoBack,
            _ => Action::None,
        }
    }

    pub fn render<D: RaylibDraw>(&self, _juno: &Juno, d: &mut D) {
        d.draw_text("JUNO", 0, 0, 5, Color::WHITE);
    }
}

impl Default for JunoUi {
    fn default() -> Self {
        Self::new()
    }
}

fn note_to_freq(note: u8) -> f32 {
    let semitone_offset = (note as i16 - 69) as f32;
    SYNTH_TUNING * (semitone_offset / 12.0).exp2()
}
