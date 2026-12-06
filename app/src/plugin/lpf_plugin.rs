use raylib::prelude::*;

use crate::audio::{Context, Lpf, Sample};
use crate::interface::draw_text_centered;
use crate::theme::{COLOR1, COLOR2, COLOR3};

use super::{Knob, nudge};

pub struct LpfPlugin {
    dsp: Lpf,
}

impl LpfPlugin {
    pub(super) fn new() -> Self {
        Self { dsp: Lpf::new() }
    }

    pub(super) fn process(&mut self, ctx: &Context, buf: &mut [Sample]) {
        for sample in buf {
            *sample = self.dsp.process(ctx, *sample);
        }
    }
}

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

    pub(super) fn handle_turn(&mut self, plugin: &mut LpfPlugin, knob: usize, delta: i16) {
        if let Some(param) = [
            &mut plugin.dsp.drive,
            &mut plugin.dsp.resonance,
            &mut plugin.dsp.cutoff,
        ]
        .into_iter()
        .nth(knob)
        {
            nudge(param, 0.1 * f32::from(delta));
        }
    }

    pub(super) fn render<D: RaylibDraw>(&self, plugin: &LpfPlugin, d: &mut D) {
        self.drive.render(d, &plugin.dsp.drive);
        self.resonance.render(d, &plugin.dsp.resonance);
        self.cutoff.render(d, &plugin.dsp.cutoff);
        draw_text_centered(d, "LPF", 64, 64, 10, Color::GREEN);
    }
}
