use raylib::prelude::*;

use crate::audio::{Context, Param, Sample};
use crate::input::Input;
use crate::interface::draw_text_centered;
use crate::ui::Action;

mod blackbird_plugin;
mod delay_plugin;
mod flanger_plugin;
mod lpf_plugin;

use blackbird_plugin::{BlackbirdPlugin, BlackbirdPluginState, BlackbirdPluginUi};
use delay_plugin::{DelayPlugin, DelayPluginState, DelayPluginUi};
use flanger_plugin::{FlangerPlugin, FlangerPluginState, FlangerPluginUi};
use lpf_plugin::{LpfPlugin, LpfPluginState, LpfPluginUi};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PluginKind {
    Lpf,
    Delay,
    Flanger,
    Blackbird,
}

pub const LIST: [PluginKind; 4] = [
    PluginKind::Lpf,
    PluginKind::Delay,
    PluginKind::Flanger,
    PluginKind::Blackbird,
];

pub struct PluginNames {
    pub full: &'static str,
    pub short: &'static str,
}

impl PluginKind {
    pub fn names(self) -> PluginNames {
        let full = match self {
            Self::Lpf => "lpf",
            Self::Delay => "delay",
            Self::Flanger => "flanger",
            Self::Blackbird => "blackbird",
        };
        let short = match self {
            Self::Blackbird => "bird",
            _ => full,
        };
        PluginNames { full, short }
    }
}

#[derive(Clone, PartialEq)]
pub enum Plugin {
    Lpf(LpfPlugin),
    Delay(DelayPlugin),
    Flanger(FlangerPlugin),
    Blackbird(BlackbirdPlugin),
}

pub enum PluginUi {
    Lpf(LpfPluginUi),
    Delay(DelayPluginUi),
    Flanger(FlangerPluginUi),
    Blackbird(BlackbirdPluginUi),
}

pub enum PluginState {
    Lpf(LpfPluginState),
    Delay(DelayPluginState),
    Flanger(FlangerPluginState),
    Blackbird(BlackbirdPluginState),
}

impl Plugin {
    pub fn new(kind: PluginKind) -> Self {
        match kind {
            PluginKind::Lpf => Self::Lpf(LpfPlugin::new()),
            PluginKind::Delay => Self::Delay(DelayPlugin::new()),
            PluginKind::Flanger => Self::Flanger(FlangerPlugin::new()),
            PluginKind::Blackbird => Self::Blackbird(BlackbirdPlugin::new()),
        }
    }

    pub fn kind(&self) -> PluginKind {
        match self {
            Self::Lpf(..) => PluginKind::Lpf,
            Self::Delay(..) => PluginKind::Delay,
            Self::Flanger(..) => PluginKind::Flanger,
            Self::Blackbird(..) => PluginKind::Blackbird,
        }
    }

    pub fn new_state(&self) -> PluginState {
        match self {
            Self::Lpf(plugin) => PluginState::Lpf(plugin.new_state()),
            Self::Delay(plugin) => PluginState::Delay(plugin.new_state()),
            Self::Flanger(plugin) => PluginState::Flanger(plugin.new_state()),
            Self::Blackbird(_) => PluginState::Blackbird(BlackbirdPluginState::default()),
        }
    }

    pub fn process(&self, state: &mut PluginState, ctx: &Context, buf: &mut [Sample]) {
        match (self, state) {
            (Self::Lpf(plugin), PluginState::Lpf(state)) => plugin.process(state, ctx, buf),
            (Self::Delay(plugin), PluginState::Delay(state)) => plugin.process(state, ctx, buf),
            (Self::Flanger(plugin), PluginState::Flanger(state)) => plugin.process(state, ctx, buf),
            (Self::Blackbird(plugin), PluginState::Blackbird(state)) => {
                plugin.process(state, ctx, buf)
            }
            _ => unreachable!("a plugin's state is created from that plugin"),
        }
    }

    pub fn new_ui(&self) -> PluginUi {
        match self {
            Self::Lpf(_) => PluginUi::Lpf(LpfPluginUi::new()),
            Self::Delay(_) => PluginUi::Delay(DelayPluginUi::new()),
            Self::Flanger(_) => PluginUi::Flanger(FlangerPluginUi::new()),
            Self::Blackbird(_) => PluginUi::Blackbird(BlackbirdPluginUi::new()),
        }
    }
}

impl PluginUi {
    pub fn handle_input(&mut self, plugin: &mut Plugin, input: Input) -> Action {
        match (self, plugin) {
            (Self::Lpf(ui), Plugin::Lpf(plugin)) => ui.handle_input(plugin, input),
            (Self::Delay(ui), Plugin::Delay(plugin)) => ui.handle_input(plugin, input),
            (Self::Flanger(ui), Plugin::Flanger(plugin)) => ui.handle_input(plugin, input),
            (Self::Blackbird(ui), Plugin::Blackbird(plugin)) => ui.handle_input(plugin, input),
            _ => Action::GoBack,
        }
    }

    pub fn render<D: RaylibDraw>(&self, plugin: &Plugin, d: &mut D) {
        match (self, plugin) {
            (Self::Lpf(ui), Plugin::Lpf(plugin)) => ui.render(plugin, d),
            (Self::Delay(ui), Plugin::Delay(plugin)) => ui.render(plugin, d),
            (Self::Flanger(ui), Plugin::Flanger(plugin)) => ui.render(plugin, d),
            (Self::Blackbird(ui), Plugin::Blackbird(plugin)) => ui.render(plugin, d),
            _ => {}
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
