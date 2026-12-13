use raylib::prelude::*;

use crate::audio::{Context, Lpf, LpfState, Sample};
use crate::input::{Input, Key};
use crate::interface::draw_text_centered;
use crate::theme::{COLOR1, COLOR2, COLOR3};

use super::{Action, Knob, nudge};

#[derive(Clone, PartialEq)]
pub struct LpfPlugin {
    dsp: Lpf,
}

pub struct LpfPluginState {
    dsp: LpfState,
}

impl LpfPlugin {
    pub(super) fn new() -> Self {
        Self { dsp: Lpf::new() }
    }

    pub(super) fn new_state(&self) -> LpfPluginState {
        LpfPluginState {
            dsp: LpfState::default(),
        }
    }

    pub(super) fn process(&self, state: &mut LpfPluginState, ctx: &Context, buf: &mut [Sample]) {
        for sample in buf {
            *sample = self.dsp.process(&mut state.dsp, ctx, *sample);
        }
    }
}

#[derive(Clone)]
pub struct LpfPluginUi {
    drive: Knob,
    resonance: Knob,
    cutoff: Knob,
}

impl LpfPluginUi {
    pub(super) fn new() -> Self {
        Self {
            drive: Knob::new(32.0, 32.0, COLOR1, "drive"),
            resonance: Knob::new(96.0, 32.0, COLOR2, "resonance"),
            cutoff: Knob::new(32.0, 96.0, COLOR3, "cutoff"),
        }
    }

    pub(super) fn handle_input(&mut self, plugin: &mut LpfPlugin, input: Input) -> Action {
        match input {
            Input::Press {
                key: Key::Backspace,
                ..
            } => return Action::GoBack,
            Input::Turn { knob: 0, delta } => nudge(&mut plugin.dsp.drive, 0.1 * f32::from(delta)),
            Input::Turn { knob: 1, delta } => {
                nudge(&mut plugin.dsp.resonance, 0.1 * f32::from(delta))
            }
            Input::Turn { knob: 2, delta } => nudge(&mut plugin.dsp.cutoff, 0.1 * f32::from(delta)),
            _ => {}
        }
        Action::None
    }

    pub(super) fn render<D: RaylibDraw>(&self, plugin: &LpfPlugin, d: &mut D) {
        self.drive.render(d, &plugin.dsp.drive);
        self.resonance.render(d, &plugin.dsp.resonance);
        self.cutoff.render(d, &plugin.dsp.cutoff);
        draw_text_centered(d, "LPF", 64, 64, 10, Color::GREEN);
    }
}
