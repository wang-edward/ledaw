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
const SNARE: usize = 2;
const SNARE_GHOST: usize = 3;
const SIDE_STICK: usize = 5;
const HAT: usize = 6;
const OPEN_HAT: usize = 7;
const TOM_HIGH: usize = 8;
const TOM_LOW: usize = 9;
const RIDE: usize = 10;

type Bar = [u16; TICKS];
type Hits = [(usize, &'static [usize])];

#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    Amen,
    Jersey,
    Phonk,
}

const STYLES: [Style; 3] = [Style::Amen, Style::Jersey, Style::Phonk];

impl Style {
    fn name(self) -> &'static str {
        match self {
            Self::Amen => "amen",
            Self::Jersey => "jersey",
            Self::Phonk => "phonk",
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct Drummer {
    kit: Drums,
    style: Style,
    density: f32,
    fills: f32,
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
        let pattern: &Hits = match (self.style, bar_index % 2) {
            (Style::Amen, _) => &[
                (KICK, &[0, 2, 10, 11]),
                (SNARE, &[4, 7, 9, 12, 15]),
                (RIDE, &[0, 2, 4, 6, 8, 10, 12, 14]),
            ],
            (Style::Jersey, _) => &[
                (KICK, &[0, 4, 8, 11, 14]),
                // (SNARE, &[4, 12]),
            ],
            (Style::Phonk, 0) => &[(KICK, &[0]), (SIDE_STICK, &[3, 6, 12])],
            (Style::Phonk, _) => &[(SIDE_STICK, &[3, 6, 12])],
        };
        for (pad, steps) in pattern {
            for step in *steps {
                put(&mut bar, step * STEP, *pad);
            }
        }
        let layers: &[(usize, &[&[usize]])] = match self.style {
            Style::Amen => &[
                (SNARE_GHOST, &[&[1, 3, 6], &[3, 6, 13], &[6, 14]]),
                (
                    HAT,
                    &[
                        &[1, 5, 9, 13],
                        &[3, 7, 11, 15],
                        &[1, 3, 5, 7, 9, 11, 13, 15],
                    ],
                ),
                (KICK, &[&[3], &[14], &[6, 14]]),
                (OPEN_HAT, &[&[10], &[14], &[6, 14]]),
            ],
            Style::Jersey => &[
                (SNARE, &[&[4, 12]]),
                (
                    HAT,
                    &[
                        &[0, 3, 4, 6, 8, 11, 14],
                        &[2, 6, 10, 14],
                        &[0, 2, 4, 6, 8, 10, 12, 14],
                    ],
                ),
                (SIDE_STICK, &[&[14, 15], &[6, 7, 14, 15], &[15]]),
                (KICK, &[&[15], &[13], &[6]]),
            ],
            Style::Phonk => &[
                (KICK, &[&[10], &[8, 10], &[7, 10]]),
                (KICK, &[&[0, 4, 8, 12]]),
                (
                    HAT,
                    &[
                        &[2, 6, 10, 14],
                        &[0, 2, 4, 6, 8, 10, 12, 14],
                        &[0, 3, 6, 8, 11, 14],
                    ],
                ),
                (SNARE, &[&[4, 12], &[12], &[4, 11]]),
            ],
        };
        let mut phrase = Rng((note as u64) << 32 ^ (bar_index / 4));
        for (pad, variations) in &layers[..(self.density * layers.len() as f32).round() as usize] {
            for step in variations[phrase.below(variations.len())] {
                put(&mut bar, step * STEP, *pad);
            }
        }
        if rng.chance(if bar_index % 4 == 3 {
            2.0 * self.fills
        } else {
            self.fills / 4.0
        }) {
            let fills: &[(usize, &Hits)] = match self.style {
                Style::Amen => &[
                    (12, &[(TOM_HIGH, &[12, 13]), (TOM_LOW, &[14, 15])]),
                    (12, &[(KICK, &[12, 14]), (SNARE, &[13, 15])]),
                    (12, &[(SNARE, &[12, 13, 14, 15]), (KICK, &[12])]),
                    (12, &[(KICK, &[15])]),
                    (
                        8,
                        &[
                            (SNARE, &[8, 11, 14]),
                            (KICK, &[10, 13]),
                            (SNARE_GHOST, &[9, 12, 15]),
                        ],
                    ),
                    (
                        8,
                        &[
                            (TOM_HIGH, &[8, 9, 10]),
                            (TOM_LOW, &[11, 12, 13]),
                            (KICK, &[14]),
                            (SNARE, &[15]),
                        ],
                    ),
                ],
                Style::Jersey => &[
                    (12, &[(KICK, &[12, 13, 14, 15])]),
                    (12, &[(SIDE_STICK, &[12, 13, 14, 15]), (KICK, &[12])]),
                    (12, &[(KICK, &[15])]),
                    (8, &[(SNARE, &[8, 10, 12, 14]), (KICK, &[8, 11, 14])]),
                    (8, &[(KICK, &[8, 11, 14]), (SIDE_STICK, &[12, 13, 14, 15])]),
                ],
                Style::Phonk => &[
                    (12, &[(SIDE_STICK, &[12, 13, 14, 15]), (KICK, &[12])]),
                    (12, &[(KICK, &[12, 15]), (SNARE, &[14])]),
                    (12, &[]),
                    (8, &[(KICK, &[8, 11, 14]), (SNARE, &[15])]),
                    (8, &[(SIDE_STICK, &[8, 10, 11, 13, 14]), (KICK, &[8, 14])]),
                ],
            };
            let earliest = 12.0 - 4.0 * self.fills;
            let options: Vec<_> = fills
                .iter()
                .filter(|(start, _)| *start as f32 >= earliest)
                .collect();
            let (start, hits) = options[rng.below(options.len())];
            bar[start * STEP..].fill(0);
            for (pad, steps) in *hits {
                for step in *steps {
                    put(&mut bar, step * STEP, *pad);
                }
            }
        }
        bar
    }

    pub fn process(&self, state: &mut DrummerState, ctx: &Context, out: &mut [Sample]) {
        let frames_per_tick = 60.0 * ctx.sample_rate as f64 / (ctx.bpm as f64 * BEAT as f64);
        let frames_per_bar = TICKS as f64 * frames_per_tick;
        state.bar = None;
        for o in out.iter_mut() {
            if let Some((note, elapsed)) = &mut state.held {
                let bar = (*elapsed as f64 / frames_per_bar) as u64;
                let in_bar = *elapsed as f64 - bar as f64 * frames_per_bar;
                if state.bar != Some(bar) {
                    *state.hits = self.generate(*note, bar);
                    state.bar = Some(bar);
                    state.next_tick = (0..TICKS)
                        .find(|&tick| self.tick_frame(tick, frames_per_tick) > in_bar - 1.0)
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
            style: Style::Amen,
            density: 0.0,
            fills: 0.0,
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
                    1 => drummer.fills = nudge(drummer.fills),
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
                    ("fills", drummer.fills),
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
