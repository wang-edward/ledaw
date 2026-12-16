use std::f32::consts::{PI, SQRT_2, TAU};

use raylib::prelude::*;

use crate::audio::{Context, Param, Sample};
use crate::input::{Input, Key};
use crate::interface::draw_text_centered;
use crate::theme::{COLOR1, COLOR2, COLOR3, COLOR4};

use super::{Action, Knob, nudge};

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    T,
    P1,
    P2,
}

#[derive(Clone, PartialEq)]
pub struct BlackbirdPlugin {
    drive: Param,
    bias: Param,
    mode: Mode,
    mix: Param,
}

#[derive(Default)]
pub struct BlackbirdPluginState {
    previous: f32,
    z1: f32,
    z2: f32,
    dc: f32,
}

impl BlackbirdPlugin {
    pub(super) fn new() -> Self {
        Self {
            drive: Param::new(12.0, 0.0, 24.0),
            bias: Param::new(0.0, -1.0, 1.0),
            mode: Mode::T,
            mix: Param::new(1.0, 0.0, 1.0),
        }
    }

    pub(super) fn process(
        &self,
        state: &mut BlackbirdPluginState,
        ctx: &Context,
        buf: &mut [Sample],
    ) {
        let bias = self.bias.get();
        let push = (-bias).max(0.0);
        let gain = 10.0_f32.powf(self.drive.get() / 20.0) * (1.0 + 0.8 * push);
        let threshold = 0.95 * bias.max(0.0).powi(6);
        let offset = 0.43 - 0.22 * bias;
        let rest = offset.tanh();
        let skew = 0.5 * self.drive.get_norm().powi(2);
        let pivot = 0.65 * (0.4 - bias) + 1.5 * push;
        let zero = (pivot * pivot + 0.0064).sqrt();
        let level = match self.mode {
            Mode::T => 1.4,
            Mode::P1 => 0.88 + 1.4 * threshold,
            Mode::P2 => 1.8 - pivot.clamp(0.0, 0.9),
        };
        let trim = (level / gain.sqrt()).min(1.0);

        const OVERSAMPLE: usize = 4;
        let rate = ctx.sample_rate * OVERSAMPLE as f32;
        let hp = 1.0 - (-TAU * 12.0 / ctx.sample_rate).exp();
        let k = (PI * 16000.0 / rate).tan();
        let d = 1.0 / (1.0 + SQRT_2 * k + k * k);
        let b0 = k * k * d;
        let a1 = 2.0 * (k * k - 1.0) * d;
        let a2 = (1.0 - SQRT_2 * k + k * k) * d;

        let mix = self.mix.get();
        for sample in buf {
            let mut wet = 0.0;
            let delta = (*sample - state.previous) / OVERSAMPLE as f32;
            for step in 1..=OVERSAMPLE {
                let mut x = (state.previous + step as f32 * delta) * gain;
                if threshold > 0.0 {
                    let a = (x.abs() - threshold).max(0.0);
                    x = (a * a / (a + 0.05 * threshold)).copysign(x);
                }
                let y = match self.mode {
                    Mode::T => (0.65 * x + offset).tanh() - rest,
                    Mode::P1 => {
                        let y = x / (1.0 + x.powi(4)).sqrt().sqrt();
                        y * (1.0 - skew * y)
                    }
                    Mode::P2 => (((x + pivot).powi(2) + 0.0064).sqrt() - zero).tanh(),
                };
                let low = b0 * y + state.z1;
                state.z1 = 2.0 * b0 * y - a1 * low + state.z2;
                state.z2 = b0 * y - a2 * low;
                wet += low;
            }
            let output = (0.92 * wet / OVERSAMPLE as f32).tanh();
            state.dc += hp * (output - state.dc);
            state.previous = *sample;
            *sample = *sample * (1.0 - mix) + (output - state.dc) * trim * mix;
        }
    }
}

pub struct BlackbirdPluginUi {
    drive: Knob,
    bias: Knob,
    mix: Knob,
}

impl BlackbirdPluginUi {
    pub(super) fn new() -> Self {
        Self {
            drive: Knob::new(32.0, 32.0, COLOR1, "drive"),
            bias: Knob::new(96.0, 32.0, COLOR2, "bias"),
            mix: Knob::new(96.0, 96.0, COLOR4, "mix"),
        }
    }

    pub(super) fn handle_input(&mut self, plugin: &mut BlackbirdPlugin, input: Input) -> Action {
        match input {
            Input::Press {
                key: Key::Backspace,
                ..
            } => return Action::GoBack,
            Input::Turn { knob, delta } => {
                let step = 0.05 * f32::from(delta);
                match knob {
                    0 => nudge(&mut plugin.drive, step),
                    1 => nudge(&mut plugin.bias, step),
                    2 => {
                        let modes = [Mode::T, Mode::P1, Mode::P2];
                        let i = modes.iter().position(|&m| m == plugin.mode).unwrap();
                        let index = i as i32 + i32::from(delta);
                        plugin.mode = modes[index.rem_euclid(modes.len() as i32) as usize];
                    }
                    3 => nudge(&mut plugin.mix, step),
                    _ => {}
                }
            }
            _ => {}
        }
        Action::None
    }

    pub(super) fn render<D: RaylibDraw>(&self, plugin: &BlackbirdPlugin, d: &mut D) {
        self.drive.render(d, &plugin.drive);
        self.bias.render(d, &plugin.bias);
        let mode = match plugin.mode {
            Mode::T => "T",
            Mode::P1 => "P1",
            Mode::P2 => "P2",
        };
        draw_text_centered(d, mode, 32, 96, 20, COLOR3);
        draw_text_centered(d, "type", 32, 116, 10, COLOR3);
        self.mix.render(d, &plugin.mix);
        draw_text_centered(d, "BLACKBIRD", 64, 64, 10, Color::WHITE);
    }
}
