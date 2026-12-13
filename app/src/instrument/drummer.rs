use raylib::prelude::*;

use crate::audio::{Context, Sample};
use crate::input::{Input, Key};
use crate::instrument::drums::{Drums, DrumsState, DrumsUi};
use crate::midi::Frame;
use crate::ui::Action;

const BEAT: usize = 48;
const STEP: usize = BEAT / 4;
const TICKS: usize = BEAT * 4;
const GAIN: f32 = 0.33;

const KICK: usize = 0;
const KICK_DIRTY: usize = 1;
const SNARE: usize = 2;
const SNARE_GHOST: usize = 3;
const RIM: usize = 4;
const HAT: usize = 6;
const OPEN_HAT: usize = 7;
const TOM_HIGH: usize = 8;
const TOM_LOW: usize = 9;
const RIDE: usize = 10;
const CRASH: usize = 11;

const AMEN_KICKS: [usize; 4] = [0, 2, 10, 11];
const AMEN_SNARES: [usize; 5] = [4, 7, 9, 12, 15];
const JERSEY_KICKS: [usize; 6] = [0, 3, 6, 8, 11, 14];
const FOOTWORK_KICKS: [f32; 12] = [1.0, 0.2, 0.7, 0.6, 0.2, 0.6, 1.0, 0.2, 0.5, 0.6, 0.2, 0.4];

type Bar = [u16; TICKS];

#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    Aphex,
    Dariacore,
    Footwork,
    Breakcore,
}

const STYLES: [Style; 4] = [
    Style::Aphex,
    Style::Dariacore,
    Style::Footwork,
    Style::Breakcore,
];

impl Style {
    fn name(self) -> &'static str {
        match self {
            Self::Aphex => "aphex",
            Self::Dariacore => "dariacore",
            Self::Footwork => "footwork",
            Self::Breakcore => "breakcore",
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct Drummer {
    kit: Drums,
    style: Style,
    density: f32,
    chaos: f32,
    swing: f32,
}

pub struct DrummerState {
    kit: DrumsState,
    held: Option<(u8, Frame)>,
    bar: Option<u64>,
    hits: Box<Bar>,
    next_tick: usize,
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn chance(&mut self, p: f32) -> bool {
        ((self.next() >> 40) as f32 / (1u64 << 24) as f32) < p
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn put(bar: &mut Bar, tick: usize, pad: usize) {
    bar[tick % TICKS] |= 1 << pad;
}

fn roll(bar: &mut Bar, pad: usize, from: usize, to: usize) {
    let mid = (from + to) / 2;
    for tick in (from..mid).step_by(STEP / 2) {
        put(bar, tick, pad);
    }
    for tick in (mid..to).step_by(STEP / 4) {
        put(bar, tick, pad);
    }
}

fn copy(bar: &mut Bar, from: usize, to: usize, len: usize) {
    for i in 0..len {
        bar[(to + i) % TICKS] = bar[(from + i) % TICKS];
    }
}

fn mangle_beat(bar: &mut Bar, rng: &mut Rng, beat: usize) {
    let start = beat * BEAT;
    match rng.below(5) {
        0 => {
            for hits in &mut bar[start..start + BEAT] {
                *hits &= !(1 << SNARE);
            }
            roll(bar, SNARE, start, start + BEAT);
        }
        1 => {
            for i in 1..4 {
                copy(bar, start, start + i * STEP, STEP);
            }
        }
        2 => copy(bar, rng.below(4) * BEAT, start, BEAT),
        3 => {
            for hits in &mut bar[start..start + BEAT] {
                *hits &= 1 << HAT;
            }
        }
        _ => roll(bar, KICK, start, start + BEAT / 2),
    }
}

impl Drummer {
    pub fn new_state(&self) -> DrummerState {
        DrummerState {
            kit: self.kit.new_state(),
            held: None,
            bar: None,
            hits: Box::new([0; TICKS]),
            next_tick: 0,
        }
    }

    fn tick_frame(&self, tick: usize, frames_per_tick: f64) -> f64 {
        let offbeat = tick % (2 * STEP) == STEP;
        let swing = if offbeat {
            self.swing as f64 * STEP as f64 / 3.0
        } else {
            0.0
        };
        (tick as f64 + swing) * frames_per_tick
    }

    fn generate(&self, note: u8, bar_index: u64) -> Bar {
        let mut rng = Rng((note as u64) << 32 ^ bar_index);
        let mut bar = [0; TICKS];
        let fill = bar_index % 4 == 3;
        let chaos = if fill {
            (self.chaos + 0.4).min(1.0)
        } else {
            self.chaos
        };
        let hat_every = if self.density > 0.5 { STEP } else { 2 * STEP };
        if bar_index.is_multiple_of(4) && bar_index > 0 {
            put(&mut bar, 0, CRASH);
        }
        match self.style {
            Style::Aphex | Style::Breakcore => {
                for step in AMEN_KICKS {
                    put(&mut bar, step * STEP, KICK);
                }
                for step in AMEN_SNARES {
                    put(&mut bar, step * STEP, SNARE);
                }
                for tick in (0..TICKS).step_by(hat_every) {
                    put(
                        &mut bar,
                        tick,
                        if self.style == Style::Aphex {
                            HAT
                        } else {
                            RIDE
                        },
                    );
                }
                for step in 0..16 {
                    if bar[step * STEP] == 0 && rng.chance(self.density * 0.3) {
                        put(&mut bar, step * STEP, SNARE_GHOST);
                    }
                }
            }
            Style::Dariacore => {
                for step in JERSEY_KICKS {
                    put(&mut bar, step * STEP, KICK_DIRTY);
                }
                put(&mut bar, 0, KICK);
                put(&mut bar, 8 * STEP, KICK);
                put(&mut bar, 4 * STEP, SNARE);
                put(&mut bar, 12 * STEP, SNARE);
                for step in [7, 15] {
                    if rng.chance(self.density) {
                        put(&mut bar, step * STEP, SNARE_GHOST);
                    }
                }
                for step in 0..16 {
                    let pad = if step % 4 == 2 && rng.chance(self.density) {
                        OPEN_HAT
                    } else {
                        HAT
                    };
                    put(&mut bar, step * STEP, pad);
                }
                if rng.chance(chaos * 0.4) {
                    copy(&mut bar, 0, TICKS / 2, TICKS / 2);
                }
            }
            Style::Footwork => {
                for (i, weight) in FOOTWORK_KICKS.iter().enumerate() {
                    if rng.chance(weight * (0.5 + self.density)) {
                        put(&mut bar, i * BEAT / 3, KICK);
                    }
                }
                put(&mut bar, BEAT, RIM);
                put(&mut bar, 3 * BEAT, RIM);
                for tick in (0..TICKS).step_by(BEAT / 6) {
                    if rng.chance(0.3 + self.density * 0.6) {
                        put(&mut bar, tick, HAT);
                    }
                }
            }
        }
        match self.style {
            Style::Aphex | Style::Dariacore => {
                for beat in 0..4 {
                    if rng.chance(chaos * 0.6) {
                        mangle_beat(&mut bar, &mut rng, beat);
                    }
                }
            }
            Style::Footwork => {
                for beat in 0..4 {
                    if rng.chance(chaos * 0.5) {
                        roll(
                            &mut bar,
                            if rng.chance(0.5) { TOM_HIGH } else { TOM_LOW },
                            beat * BEAT,
                            (beat + 1) * BEAT,
                        );
                    }
                }
            }
            Style::Breakcore => {
                let chunk = BEAT / 2;
                let source = bar;
                for half in 0..8 {
                    if rng.chance(chaos) {
                        let from = rng.below(8) * chunk;
                        bar[half * chunk..(half + 1) * chunk]
                            .copy_from_slice(&source[from..from + chunk]);
                    }
                }
                if rng.chance(chaos) {
                    roll(&mut bar, SNARE, 3 * BEAT, TICKS);
                }
            }
        }
        if fill {
            roll(&mut bar, SNARE, 3 * BEAT + BEAT / 2, TICKS);
        }
        bar
    }

    pub fn process(&self, state: &mut DrummerState, ctx: &Context, out: &mut [Sample]) {
        let frames_per_tick = 60.0 * ctx.sample_rate as f64 / (ctx.bpm as f64 * BEAT as f64);
        let frames_per_bar = TICKS as f64 * frames_per_tick;
        for o in out.iter_mut() {
            if let Some((note, elapsed)) = &mut state.held {
                let bar = (*elapsed as f64 / frames_per_bar) as u64;
                let in_bar = *elapsed as f64 - bar as f64 * frames_per_bar;
                if state.bar != Some(bar) {
                    *state.hits = self.generate(*note, bar);
                    state.bar = Some(bar);
                    state.next_tick = (0..TICKS)
                        .find(|&tick| self.tick_frame(tick, frames_per_tick) >= in_bar)
                        .unwrap_or(TICKS);
                }
                while state.next_tick < TICKS
                    && self.tick_frame(state.next_tick, frames_per_tick) <= in_bar
                {
                    for pad in 0..12 {
                        if state.hits[state.next_tick] & (1 << pad) != 0 {
                            state.kit.note_on(pad, 0);
                        }
                    }
                    state.next_tick += 1;
                }
                *elapsed += 1;
            }
            self.kit
                .process(&mut state.kit, ctx, std::slice::from_mut(o));
            *o *= GAIN;
        }
    }
}

impl DrummerState {
    pub fn note_on(&mut self, note: u8, offset: Frame) {
        self.held = Some((note, offset));
        self.bar = None;
    }

    pub fn note_off(&mut self, note: u8) {
        if self.held.is_some_and(|(held, _)| held == note) {
            self.held = None;
        }
    }

    pub fn all_notes_off(&mut self) {
        self.held = None;
        self.kit.all_notes_off();
    }
}

impl Default for Drummer {
    fn default() -> Self {
        Self {
            kit: Drums::default(),
            style: Style::Aphex,
            density: 0.5,
            chaos: 0.3,
            swing: 0.0,
        }
    }
}

pub struct DrummerUi {
    kit: Option<DrumsUi>,
}

impl DrummerUi {
    pub fn new() -> Self {
        Self { kit: None }
    }

    pub fn handle_input(&mut self, drummer: &mut Drummer, input: Input) -> Action {
        match (&mut self.kit, input) {
            (Some(kit), _) => {
                if let Action::GoBack = kit.handle_input(&mut drummer.kit, input) {
                    self.kit = None;
                }
            }
            (
                None,
                Input::Press {
                    key: Key::Backspace,
                    ..
                },
            ) => return Action::GoBack,
            (
                None,
                Input::Press {
                    key: Key::Enter, ..
                },
            ) => self.kit = Some(DrumsUi::new()),
            (None, Input::Turn { knob, delta }) => {
                let nudge = |value: f32| (value + 0.05 * f32::from(delta)).clamp(0.0, 1.0);
                match knob {
                    0 => drummer.density = nudge(drummer.density),
                    1 => drummer.chaos = nudge(drummer.chaos),
                    2 => drummer.swing = nudge(drummer.swing),
                    _ => {
                        let i = STYLES.iter().position(|&s| s == drummer.style).unwrap_or(0);
                        let n = STYLES.len() as i16;
                        drummer.style = STYLES[(i as i16 + delta).rem_euclid(n) as usize];
                    }
                }
            }
            _ => {}
        }
        Action::None
    }

    pub fn render<D: RaylibDraw>(&self, drummer: &Drummer, d: &mut D) {
        match &self.kit {
            Some(kit) => kit.render(&drummer.kit, d),
            None => {
                d.draw_text(drummer.style.name(), 4, 4, 10, Color::GREEN);
                for (i, (name, value)) in [
                    ("density", drummer.density),
                    ("chaos", drummer.chaos),
                    ("swing", drummer.swing),
                ]
                .iter()
                .enumerate()
                {
                    let y = 28 + i as i32 * 28;
                    d.draw_text(name, 4, y, 10, Color::WHITE);
                    d.draw_rectangle(4, y + 12, 120, 6, Color::DARKGRAY);
                    d.draw_rectangle(4, y + 12, (120.0 * value) as i32, 6, Color::ORANGE);
                }
            }
        }
    }
}

impl Default for DrummerUi {
    fn default() -> Self {
        Self::new()
    }
}
