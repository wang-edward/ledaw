use raylib::prelude::*;

use crate::audio::Flanger;
use crate::input::{Input, Key};
use crate::interface::draw_text_centered;
use crate::theme::{COLOR1, COLOR2, COLOR3, COLOR4};

use super::{Action, Knob, nudge};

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

    pub(super) fn handle_input(&mut self, plugin: &mut Flanger, input: Input) -> Action {
        match input {
            Input::Press {
                key: Key::Backspace,
                ..
            } => return Action::GoBack,
            Input::Turn { knob: 0, delta } => nudge(&mut plugin.rate, 0.1 * f32::from(delta)),
            Input::Turn { knob: 1, delta } => nudge(&mut plugin.depth, 0.1 * f32::from(delta)),
            Input::Turn { knob: 2, delta } => nudge(&mut plugin.feedback, 0.1 * f32::from(delta)),
            Input::Turn { knob: 3, delta } => nudge(&mut plugin.mix, 0.1 * f32::from(delta)),
            _ => {}
        }
        Action::None
    }

    pub(super) fn render<D: RaylibDraw>(&self, plugin: &Flanger, d: &mut D) {
        self.rate.render(d, &plugin.rate);
        self.depth.render(d, &plugin.depth);
        self.feedback.render(d, &plugin.feedback);
        self.mix.render(d, &plugin.mix);
        draw_text_centered(d, "FLANGER", 64, 64, 10, Color::SKYBLUE);
    }
}
