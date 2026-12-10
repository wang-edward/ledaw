use raylib::prelude::*;

use crate::audio::{Context, Param, Sample};
use crate::input::Input;
use crate::interface::draw_text_centered;
use crate::ui::Action;

mod delay_plugin;
mod flanger_plugin;
mod lpf_plugin;

use delay_plugin::{DelayPlugin, DelayPluginState, DelayPluginUi};
use flanger_plugin::{FlangerPlugin, FlangerPluginState, FlangerPluginUi};
use lpf_plugin::{LpfPlugin, LpfPluginState, LpfPluginUi};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PluginKind {
    Lpf,
    Delay,
    Flanger,
}

pub const LIST: [PluginKind; 3] = [PluginKind::Lpf, PluginKind::Delay, PluginKind::Flanger];

impl PluginKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Lpf => "lpf",
            Self::Delay => "delay",
            Self::Flanger => "flanger",
        }
    }
}

#[derive(Clone)]
pub enum Plugin {
    Lpf(LpfPlugin, LpfPluginUi),
    Delay(DelayPlugin, DelayPluginUi),
    Flanger(FlangerPlugin, FlangerPluginUi),
}

pub enum PluginState {
    Lpf(LpfPluginState),
    Delay(DelayPluginState),
    Flanger(FlangerPluginState),
}

impl Plugin {
    pub fn new(kind: PluginKind) -> Self {
        match kind {
            PluginKind::Lpf => Self::Lpf(LpfPlugin::new(), LpfPluginUi::new()),
            PluginKind::Delay => Self::Delay(DelayPlugin::new(), DelayPluginUi::new()),
            PluginKind::Flanger => Self::Flanger(FlangerPlugin::new(), FlangerPluginUi::new()),
        }
    }

    pub fn kind(&self) -> PluginKind {
        match self {
            Self::Lpf(..) => PluginKind::Lpf,
            Self::Delay(..) => PluginKind::Delay,
            Self::Flanger(..) => PluginKind::Flanger,
        }
    }

    pub fn new_state(&self) -> PluginState {
        match self {
            Self::Lpf(plugin, _) => PluginState::Lpf(plugin.new_state()),
            Self::Delay(plugin, _) => PluginState::Delay(plugin.new_state()),
            Self::Flanger(plugin, _) => PluginState::Flanger(plugin.new_state()),
        }
    }

    pub fn process(&self, state: &mut PluginState, ctx: &Context, buf: &mut [Sample]) {
        match (self, state) {
            (Self::Lpf(plugin, _), PluginState::Lpf(state)) => plugin.process(state, ctx, buf),
            (Self::Delay(plugin, _), PluginState::Delay(state)) => plugin.process(state, ctx, buf),
            (Self::Flanger(plugin, _), PluginState::Flanger(state)) => {
                plugin.process(state, ctx, buf)
            }
            _ => unreachable!("a plugin's state is created from that plugin"),
        }
    }

    pub fn handle_input(&mut self, input: Input) -> Action {
        match self {
            Self::Lpf(plugin, ui) => ui.handle_input(plugin, input),
            Self::Delay(plugin, ui) => ui.handle_input(plugin, input),
            Self::Flanger(plugin, ui) => ui.handle_input(plugin, input),
        }
    }

    pub fn render<D: RaylibDraw>(&self, d: &mut D) {
        match self {
            Self::Lpf(plugin, ui) => ui.render(plugin, d),
            Self::Delay(plugin, ui) => ui.render(plugin, d),
            Self::Flanger(plugin, ui) => ui.render(plugin, d),
        }
    }
}

#[derive(Clone)]
pub struct Knob {
    pos: Vector2,
    radius: f32,
    color: Color,
    name: &'static str,
}

impl Knob {
    fn new(x: f32, y: f32, color: Color, name: &'static str) -> Self {
        Self {
            pos: Vector2::new(x, y),
            radius: 10.0,
            color,
            name,
        }
    }

    fn render<D: RaylibDraw>(&self, d: &mut D, param: &Param) {
        let angle = param.get_norm() * 360.0;
        d.draw_circle_sector(self.pos, self.radius, 0.0, angle, 360, self.color);
        draw_text_centered(
            d,
            self.name,
            self.pos.x as i32,
            (self.pos.y + 20.0) as i32,
            10,
            self.color,
        );
    }
}

fn nudge(param: &mut Param, delta: f32) {
    param.set_norm(param.get_norm() + delta);
}
