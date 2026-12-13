use raylib::prelude::*;

use crate::audio::{Context, Flanger, FlangerState, Sample};
use crate::input::{Input, Key};
use crate::interface::draw_text_centered;
use crate::theme::{COLOR1, COLOR2, COLOR3, COLOR4};

use super::{Action, Knob, nudge};

#[derive(Clone, PartialEq)]
pub struct FlangerPlugin {
    dsp: Flanger,
}

pub struct FlangerPluginState {
    dsp: FlangerState,
}

impl FlangerPlugin {
    pub(super) fn new() -> Self {
        Self {
            dsp: Flanger::new(),
        }
    }

    pub(super) fn new_state(&self) -> FlangerPluginState {
        FlangerPluginState {
            dsp: FlangerState::new(4_800),
        }
    }

    pub(super) fn process(
        &self,
        state: &mut FlangerPluginState,
        ctx: &Context,
        buf: &mut [Sample],
    ) {
        for sample in buf {
            *sample = self.dsp.process(&mut state.dsp, ctx, *sample);
        }
    }
}

#[derive(Clone)]
pub struct FlangerPluginUi {
    rate: Knob,
    depth: Knob,
    feedback: Knob,
    mix: Knob,
}

impl FlangerPluginUi {
    pub(super) fn new() -> Self {
        Self {
            rate: Knob::new(32.0, 32.0, COLOR1, "rate"),
            depth: Knob::new(96.0, 32.0, COLOR2, "depth"),
            feedback: Knob::new(32.0, 96.0, COLOR3, "feedback"),
            mix: Knob::new(96.0, 96.0, COLOR4, "mix"),
        }
    }

    pub(super) fn handle_input(&mut self, plugin: &mut FlangerPlugin, input: Input) -> Action {
        match input {
            Input::Press {
                key: Key::Backspace,
                ..
            } => return Action::GoBack,
            Input::Turn { knob: 0, delta } => nudge(&mut plugin.dsp.rate, 0.1 * f32::from(delta)),
            Input::Turn { knob: 1, delta } => nudge(&mut plugin.dsp.depth, 0.1 * f32::from(delta)),
            Input::Turn { knob: 2, delta } => {
                nudge(&mut plugin.dsp.feedback, 0.1 * f32::from(delta))
            }
            Input::Turn { knob: 3, delta } => nudge(&mut plugin.dsp.mix, 0.1 * f32::from(delta)),
            _ => {}
        }
        Action::None
    }

    pub(super) fn render<D: RaylibDraw>(&self, plugin: &FlangerPlugin, d: &mut D) {
        self.rate.render(d, &plugin.dsp.rate);
        self.depth.render(d, &plugin.dsp.depth);
        self.feedback.render(d, &plugin.dsp.feedback);
        self.mix.render(d, &plugin.dsp.mix);
        draw_text_centered(d, "FLANGER", 64, 64, 10, Color::SKYBLUE);
    }
}
