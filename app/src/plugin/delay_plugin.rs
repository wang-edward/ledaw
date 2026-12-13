use raylib::prelude::*;

use crate::audio::{Context, Delay, DelayState, Sample};
use crate::input::{Input, Key};
use crate::interface::draw_text_centered;
use crate::theme::{COLOR1, COLOR2, COLOR3};

use super::{Action, Knob, nudge};

#[derive(Clone, PartialEq)]
pub struct DelayPlugin {
    dsp: Delay,
}

pub struct DelayPluginState {
    dsp: DelayState,
}

impl DelayPlugin {
    pub(super) fn new() -> Self {
        Self { dsp: Delay::new() }
    }

    pub(super) fn new_state(&self) -> DelayPluginState {
        DelayPluginState {
            dsp: DelayState::new(48_000),
        }
    }

    pub(super) fn process(&self, state: &mut DelayPluginState, ctx: &Context, buf: &mut [Sample]) {
        for sample in buf {
            *sample = self.dsp.process(&mut state.dsp, ctx, *sample);
        }
    }
}

#[derive(Clone)]
pub struct DelayPluginUi {
    delay_time: Knob,
    feedback: Knob,
    mix: Knob,
}

impl DelayPluginUi {
    pub(super) fn new() -> Self {
        Self {
            delay_time: Knob::new(32.0, 32.0, COLOR1, "delay_time"),
            feedback: Knob::new(96.0, 32.0, COLOR2, "feedback"),
            mix: Knob::new(32.0, 96.0, COLOR3, "mix"),
        }
    }

    pub(super) fn handle_input(&mut self, plugin: &mut DelayPlugin, input: Input) -> Action {
        match input {
            Input::Press {
                key: Key::Backspace,
                ..
            } => return Action::GoBack,
            Input::Turn { knob: 0, delta } => {
                nudge(&mut plugin.dsp.delay_time, 0.1 * f32::from(delta))
            }
            Input::Turn { knob: 1, delta } => {
                nudge(&mut plugin.dsp.feedback, 0.1 * f32::from(delta))
            }
            Input::Turn { knob: 2, delta } => nudge(&mut plugin.dsp.mix, 0.1 * f32::from(delta)),
            _ => {}
        }
        Action::None
    }

    pub(super) fn render<D: RaylibDraw>(&self, plugin: &DelayPlugin, d: &mut D) {
        self.delay_time.render(d, &plugin.dsp.delay_time);
        self.feedback.render(d, &plugin.dsp.feedback);
        self.mix.render(d, &plugin.dsp.mix);
        draw_text_centered(d, "DELAY", 64, 64, 10, Color::PURPLE);
    }
}
