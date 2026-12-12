use std::time::{SystemTime, UNIX_EPOCH};

use raylib::prelude::*;

use ledaw::input::{Input, Mods, POLL_KEYS};
use ledaw::instrument::{Instrument, InstrumentKind};
use ledaw::interface::{HEIGHT, WIDTH};
use ledaw::midi::beats_to_frames;
use ledaw::project::{Project, Track, TrackSource};
use ledaw::session::Session;
use ledaw::ui::{App, Icons};

/// SplitMix64. No `rand` dependency, seedable for reproducible runs.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn coin(&mut self) -> bool {
        self.next() & 1 == 1
    }
}

fn main() {
    let sr = 48_000.0;
    let tempo = 120.0f32;

    let project = Project {
        bpm: tempo,
        tracks: vec![
            Track::new(TrackSource::Instrument {
                instrument: Instrument::new(InstrumentKind::Sampler),
                clips: vec![ledaw::project::MidiClip {
                    start: 1000,
                    length: 200_000,
                    notes: vec![
                        ledaw::midi::Note {
                            start: 0,
                            end: 50_000,
                            note: 60,
                        },
                        ledaw::midi::Note {
                            start: 30_000,
                            end: 300_000,
                            note: 64,
                        },
                    ],
                }],
            }),
            Track::new(TrackSource::Audio {
                clips: vec![
                    ledaw::project::AudioClip::new(
                        5,
                        ledaw::audio::AudioBuffer {
                            samples: (0..90_000).map(|i| (i as f32 * 0.01).sin()).collect(),
                            sample_rate: 44_100.0,
                        },
                    ),
                    ledaw::project::AudioClip::new(
                        150_000,
                        ledaw::audio::AudioBuffer {
                            samples: vec![0.5; 3],
                            sample_rate: 48_000.0,
                        },
                    ),
                    ledaw::project::AudioClip::new(
                        300_000,
                        ledaw::audio::AudioBuffer {
                            samples: vec![0.0; 1],
                            sample_rate: 96_000.0,
                        },
                    ),
                ],
            }),
        ],
    };
    let (session, mut engine) = Session::new(project, sr);

    let (mut rl, thread) = raylib::init().size(512, 512).title("LeDaw fuzz").build();
    rl.set_exit_key(None);

    let mut target = rl
        .load_render_texture(&thread, WIDTH as u32, HEIGHT as u32)
        .expect("render texture");
    let icons = Icons::load(&mut rl, &thread);
    let mut app = App::new(session, icons);

    let seed = std::env::args()
        .nth(1)
        .map(|seed| seed.parse().expect("fuzz seed must be a u64"))
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos() as u64
        });
    let mut rng = Rng(seed);

    const NUM_INPUTS: usize = 100_000;
    println!("fuzz: seed={seed}, sending {NUM_INPUTS} random inputs...");

    for _ in 0..NUM_INPUTS {
        let key = POLL_KEYS[rng.below(POLL_KEYS.len() as u64) as usize];
        let mods = match (rng.coin(), rng.coin()) {
            (false, false) => Mods::None,
            (true, false) => Mods::Shift,
            (false, true) => Mods::Meta,
            (true, true) => Mods::ShiftMeta,
        };
        app.handle_input(match rng.below(3) {
            0 => Input::Press { key, mods },
            1 => Input::Release { key, mods },
            _ => Input::Turn {
                knob: rng.below(4) as usize,
                delta: if rng.coin() { -1 } else { 1 },
            },
        });

        let frames = match rng.below(100) {
            0 => beats_to_frames(0.1 + rng.below(10) as f32 * 0.1, tempo, sr) as usize,
            _ => 64,
        };
        engine.process_block(&mut vec![0.0; frames]);

        // draw UI into the offscreen target (texture mode directly on rl,
        // skipping begin_drawing/end_drawing so we don't get fps-capped)
        {
            let mut td = rl.begin_texture_mode(&thread, &mut target);
            td.clear_background(Color::BLACK);
            app.render(&mut td);
        }
    }

    println!("fuzz: completed {NUM_INPUTS} inputs without crash");
}
