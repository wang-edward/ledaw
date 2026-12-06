use raylib::prelude::*;

use crate::audio::{Context, Delay, Sample};
use crate::interface::draw_text_centered;
use crate::theme::{COLOR1, COLOR2, COLOR3};

use super::{Knob, nudge};

pub struct DelayPlugin {
    dsp: Delay,
}

impl DelayPlugin {
    pub(super) fn new() -> Self {
        Self {
            dsp: Delay::new(48_000),
        }
    }

    pub(super) fn process(&mut self, ctx: &Context, buf: &mut [Sample]) {
        for sample in buf {
            *sample = self.dsp.process(ctx, *sample);
        }
    }
}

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

    pub(super) fn handle_turn(&mut self, plugin: &mut DelayPlugin, knob: usize, delta: i16) {
        if let Some(param) = [
            &mut plugin.dsp.delay_time,
            &mut plugin.dsp.feedback,
            &mut plugin.dsp.mix,
        ]
        .into_iter()
        .nth(knob)
        {
            nudge(param, 0.1 * f32::from(delta));
        }
    }

    pub(super) fn render<D: RaylibDraw>(&self, plugin: &DelayPlugin, d: &mut D) {
        self.delay_time.render(d, &plugin.dsp.delay_time);
        self.feedback.render(d, &plugin.dsp.feedback);
        self.mix.render(d, &plugin.dsp.mix);
        draw_text_centered(d, "DELAY", 64, 64, 10, Color::PURPLE);
    }
}
