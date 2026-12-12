use raylib::prelude::*;

use ledaw::audio::AudioBuffer;
use ledaw::input::{Input, Key, Mods};
use ledaw::interface::{HEIGHT, WIDTH};
use ledaw::project::{AudioClip, Project, Track, TrackSource};
use ledaw::session::Session;
use ledaw::ui::{App, Icons};

fn main() {
    let sr = 48_000.0;
    let samples: Vec<f32> = (0..(sr as usize * 64))
        .map(|i| (i as f32 * 0.01).sin())
        .collect();
    let tracks = (0..4)
        .map(|_| {
            Track::new(TrackSource::Audio {
                clips: vec![AudioClip::new(
                    0,
                    AudioBuffer {
                        samples: samples.clone(),
                        sample_rate: sr,
                    },
                )],
            })
        })
        .collect();
    let (session, _engine) = Session::new(Project { bpm: 120.0, tracks }, sr);
    let (mut rl, thread) = raylib::init().size(128, 128).title("bench").build();
    let mut target = rl
        .load_render_texture(&thread, WIDTH as u32, HEIGHT as u32)
        .unwrap();
    let mut app = App::new(session, Icons::default());
    for zoom_outs in 0..7 {
        let t = std::time::Instant::now();
        for _ in 0..30 {
            let mut td = rl.begin_texture_mode(&thread, &mut target);
            app.render(&mut td);
        }
        println!(
            "BENCH zoom_outs={zoom_outs}: {:.2} ms/frame",
            t.elapsed().as_secs_f64() * 1000.0 / 30.0
        );
        app.handle_input(Input::Press {
            key: Key::LeftBracket,
            mods: Mods::None,
        });
    }
}
