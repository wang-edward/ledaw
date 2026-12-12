//! ledaw — Rust port of the Zig groovebox engine.

pub mod audio;
pub mod audio_in;
pub mod audio_out;
pub mod engine;
#[cfg(feature = "hw")]
pub mod hw;
pub mod input;
pub mod instrument;
pub mod midi;
pub mod plugin;
pub mod project;
pub mod session;
pub mod theme;

pub mod interface;
pub mod ui;

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use proptest::collection::vec;
    use proptest::prelude::*;

    use crate::audio::{AudioBuffer, Context};
    use crate::engine::Engine;
    use crate::input::{Input, Mods, POLL_KEYS};
    use crate::instrument::juno::Juno;
    use crate::instrument::sampler::{Sampler, SamplerUi};
    use crate::instrument::{Instrument, InstrumentKind};
    use crate::midi::{self, Note};
    use crate::project::{AudioClip, MidiClip, Project, Track, TrackSource};
    use crate::session::Session;
    use crate::ui::{App, Icons};

    const SR: f32 = 48_000.0;
    const BLOCK: usize = 256;

    fn sampler_track() -> Track {
        Track::new(TrackSource::Instrument {
            instrument: Instrument::new(InstrumentKind::Sampler),
            clips: Vec::new(),
        })
    }

    fn session(tracks: Vec<Track>) -> (Session, Engine) {
        Session::new(Project { bpm: 120.0, tracks }, SR)
    }

    #[test]
    fn synth_produces_finite_audio_and_releases() {
        let ctx = Context::new(SR, 120.0);
        let synth = Juno::new();
        let mut state = synth.new_state();
        let mut out = vec![0.0; BLOCK];

        state.note_on(69); // A4
        state.note_on(72);

        let mut peak = 0.0f32;
        for _ in 0..50 {
            synth.process(&mut state, &ctx, &mut out);
            for &s in out.iter() {
                assert!(s.is_finite(), "non-finite sample");
                peak = peak.max(s.abs());
            }
        }
        assert!(peak > 0.0, "synth was silent");

        state.note_off(69);
        state.note_off(72);
        // run long enough for the 0.6s release to finish
        for _ in 0..(SR as usize / BLOCK + 200) {
            synth.process(&mut state, &ctx, &mut out);
        }
        assert!(state.is_idle(), "voices never returned to idle");
    }

    #[test]
    fn sampler_produces_audio() {
        let ctx = Context::new(SR, 120.0);
        let sampler = Sampler::default();
        let mut state = sampler.new_state();
        let mut out = vec![0.0; BLOCK];

        state.note_on(60);
        let mut peak = 0.0f32;
        for _ in 0..400 {
            sampler.process(&mut state, &ctx, &mut out);
            peak = peak.max(out.iter().fold(0.0, |peak, sample| peak.max(sample.abs())));
        }

        assert!(out.iter().all(|sample| sample.is_finite()));
        assert!(peak > 0.0, "sampler was silent");
    }

    #[test]
    fn engine_clears_released_sampler_audio() {
        let (mut session, mut engine) = session(vec![sampler_track()]);
        let mut out = vec![0.0; BLOCK];

        session.note_on(60);
        let mut peak = 0.0f32;
        for _ in 0..400 {
            engine.process_block(&mut out);
            peak = peak.max(out.iter().fold(0.0, |peak, sample| peak.max(sample.abs())));
        }
        assert!(peak > 0.0);

        session.note_off(60);
        engine.process_block(&mut out);
        assert!(out.iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn recording_preview_shows_completed_and_held_notes() {
        let (mut session, mut engine) = session(vec![sampler_track()]);
        let record_start = 4 * BLOCK as u64;
        session.set_playhead(record_start);
        session.toggle_record();
        assert!(session.is_recording_track(0));

        session.note_on(60);
        let mut out = vec![0.0; BLOCK];
        engine.process_block(&mut out);

        let preview: Vec<_> = session.recording_preview_notes().collect();
        assert_eq!(preview.len(), 1);
        assert_eq!(preview[0].start, record_start);
        assert_eq!(preview[0].end, record_start + BLOCK as u64);
        assert_eq!(preview[0].note, 60);

        session.note_off(60);
        let preview: Vec<_> = session.recording_preview_notes().collect();
        assert_eq!(preview.len(), 1);
        assert_eq!(preview[0].end, record_start + BLOCK as u64);

        session.toggle_record();
        assert!(!session.is_recording_track(0));
        assert_eq!(session.recording_preview_notes().count(), 0);
    }

    #[test]
    fn audio_clip_plays_only_while_transport_runs() {
        let audio = AudioBuffer::decode_wav(include_bytes!("../assets/samples/perfect.wav"));
        let (mut session, mut engine) = session(vec![Track::new(TrackSource::Audio {
            clips: vec![AudioClip::new(0, audio)],
        })]);
        let mut out = vec![0.0; BLOCK];

        engine.process_block(&mut out);
        assert!(out.iter().all(|sample| *sample == 0.0));

        session.toggle_play();
        engine.process_block(&mut out);
        assert!(out.iter().any(|sample| *sample != 0.0));
    }

    #[test]
    fn audio_recording_commits_to_the_starting_track() {
        let (mut session, _engine) = session(vec![
            Track::new(TrackSource::Audio { clips: Vec::new() }),
            sampler_track(),
        ]);

        session.toggle_record();
        session.set_active_track(1);
        {
            let input = session.input();
            let mut input = input.lock().unwrap();
            input.sample_rate = 44_100.0;
            input.samples.extend([0.0, 0.5]);
        }
        session.toggle_record();

        let TrackSource::Audio { clips } = &session.track(0).source else {
            panic!("recording destination was not an audio track");
        };
        assert_eq!(clips.len(), 1);
        assert_eq!(clips[0].start, 0);
        assert_eq!(clips[0].audio.sample_rate, 44_100.0);
        assert_eq!(clips[0].audio.samples, [0.0, 0.5]);
    }

    #[test]
    fn midi_take_owns_clip_relative_notes() {
        let (mut session, mut engine) = session(vec![sampler_track()]);
        session.set_playhead(500);
        session.toggle_record();
        engine.process_block(&mut [0.0; 10]);
        session.note_on(60);
        engine.process_block(&mut [0.0; 90]);
        session.toggle_play();
        let TrackSource::Instrument { clips, .. } = &session.track(0).source else {
            unreachable!()
        };
        assert_eq!(clips.len(), 1);
        assert_eq!((clips[0].start, clips[0].length), (500, 100));
        let notes = &clips[0].notes;
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].start, 10);
        assert_eq!(notes[0].end, 100);
        assert_eq!(notes[0].note, 60);
    }

    #[test]
    fn beats_frames_round_trip() {
        let f = midi::beats_to_frames(4.0, 120.0, SR);
        let b = midi::frames_to_beats(f, 120.0, SR);
        assert!((b - 4.0).abs() < 1e-3);
    }

    #[test]
    fn engine_two_track_demo_renders() {
        use crate::midi::{Note, beats_to_frames};
        use crate::plugin::{Plugin, PluginKind};
        use crate::project::{Id, PluginSlot};
        let sr = SR;
        let mk = |b0: f32, b1: f32, n: u8| Note {
            start: beats_to_frames(b0, 120.0, sr),
            end: beats_to_frames(b1, 120.0, sr),
            note: n,
        };
        let lead = [mk(0.0, 0.9, 60), mk(1.0, 1.9, 67), mk(2.0, 2.9, 69)];
        let bass = [mk(0.0, 2.0, 48), mk(2.0, 4.0, 43)];
        let slot = |kind| PluginSlot {
            id: Id::unique(),
            plugin: Plugin::new(kind),
        };

        let mut lead_track = Track::new(TrackSource::Instrument {
            instrument: Instrument::new(InstrumentKind::Sampler),
            clips: vec![MidiClip {
                start: 0,
                length: lead.iter().map(|n| n.end).max().unwrap(),
                notes: lead.to_vec(),
            }],
        });
        lead_track.plugins.push(slot(PluginKind::Lpf));
        let mut bass_track = Track::new(TrackSource::Instrument {
            instrument: Instrument::new(InstrumentKind::Sampler),
            clips: vec![MidiClip {
                start: 0,
                length: bass.iter().map(|n| n.end).max().unwrap(),
                notes: bass.to_vec(),
            }],
        });
        bass_track.plugins.push(slot(PluginKind::Delay));
        bass_track.plugins.push(slot(PluginKind::Flanger));
        let (mut session, mut engine) = session(vec![lead_track, bass_track]);
        assert_eq!(session.track_count(), 2);

        session.toggle_play();
        let mut peak = 0.0f32;
        for _ in 0..400 {
            let mut buf = vec![0.0f32; BLOCK];
            engine.process_block(&mut buf);
            for &s in &buf {
                assert!(s.is_finite());
                peak = peak.max(s.abs());
            }
        }
        assert!(peak > 0.0, "demo timeline produced silence");
    }

    #[derive(Clone, Debug)]
    enum Clips {
        Midi(Vec<MidiClip>),
        Audio(Vec<AudioClip>),
    }

    fn midi_clip(notes: std::ops::Range<usize>) -> impl Strategy<Value = MidiClip> {
        let note = (0..1200u64, 1..500u64, 60..62u8).prop_map(|(start, length, note)| Note {
            start,
            end: start + length,
            note,
        });
        (0..2000u64, 1..1000u64, vec(note, notes)).prop_map(|(start, length, notes)| MidiClip {
            start,
            length,
            notes,
        })
    }

    fn clips() -> impl Strategy<Value = Clips> {
        let midi = midi_clip(0..6);
        let audio = (
            0..2000u64,
            1..1000usize,
            prop_oneof![Just(SR), Just(44_100.0)],
        )
            .prop_map(|(start, len, sample_rate)| {
                AudioClip::new(
                    start,
                    AudioBuffer {
                        samples: vec![0.0; len],
                        sample_rate,
                    },
                )
            });
        prop_oneof![
            vec(midi, 0..5).prop_map(Clips::Midi),
            vec(audio, 0..5).prop_map(Clips::Audio),
        ]
    }

    fn hear(session: &Session, frames: &[midi::Frame]) -> Vec<Vec<(usize, u64)>> {
        let mut heard = Vec::new();
        for &at in frames {
            let mut sounding = Vec::new();
            match &session.track(0).source {
                TrackSource::Instrument { clips, .. } => {
                    for clip in clips {
                        for note in &clip.notes {
                            let start = clip.start + note.start;
                            let end = clip.start + note.end.min(clip.length);
                            if start <= at && at < end {
                                sounding.push((0, note.note as u64));
                            }
                        }
                    }
                }
                TrackSource::Audio { clips } => {
                    for clip in clips {
                        if clip.start <= at && at < clip.end(SR) {
                            let index = clip.sample_index(at, clip.audio.sample_rate / SR);
                            sounding.push((Arc::as_ptr(&clip.audio) as usize, index as u64));
                        }
                    }
                }
            }
            sounding.sort();
            heard.push(sounding);
        }
        heard
    }

    fn clip_session(clips: Clips) -> (Session, Engine) {
        let source = match clips {
            Clips::Midi(clips) => TrackSource::Instrument {
                instrument: Instrument::new(InstrumentKind::Sampler),
                clips,
            },
            Clips::Audio(clips) => TrackSource::Audio { clips },
        };
        session(vec![Track::new(source)])
    }

    fn render(
        instrument: Instrument,
        clips: Vec<MidiClip>,
        seek: midi::Frame,
        blocks: usize,
    ) -> Vec<f32> {
        let (mut session, mut engine) = session(vec![Track::new(TrackSource::Instrument {
            instrument,
            clips,
        })]);
        session.set_playhead(seek);
        session.toggle_play();
        let mut out = vec![0.0; blocks * BLOCK];
        for block in out.chunks_mut(BLOCK) {
            engine.process_block(block);
        }
        out
    }

    fn input() -> impl Strategy<Value = Input> {
        let key = prop::sample::select(POLL_KEYS.to_vec());
        let mods = prop::sample::select(vec![Mods::None, Mods::Shift, Mods::Meta, Mods::ShiftMeta]);
        prop_oneof![
            3 => (key.clone(), mods.clone()).prop_map(|(key, mods)| Input::Press { key, mods }),
            1 => (key, mods).prop_map(|(key, mods)| Input::Release { key, mods }),
            1 => (0..4usize, prop_oneof![Just(-1i16), Just(1)])
                .prop_map(|(knob, delta)| Input::Turn { knob, delta }),
        ]
    }

    proptest! {
        #[test]
        fn random_keys_dont_crash(clips in clips(), inputs in vec(input(), 0..200)) {
            let (session, mut engine) = clip_session(clips);
            let mut app = App::new(session, Icons::default());
            for input in inputs {
                app.handle_input(input);
                engine.process_block(&mut [0.0; 64]);
            }
        }

        #[test]
        fn overlapping_clips_add_up(a in midi_clip(0..4), b in midi_clip(0..4)) {
            let ones = Instrument::Sampler(
                Sampler::new(AudioBuffer {
                    samples: vec![1.0; SR as usize],
                    sample_rate: SR,
                }),
                SamplerUi::new(),
            );
            let both = render(ones.clone(), vec![a.clone(), b.clone()], 0, 20);
            let a = render(ones.clone(), vec![a], 0, 20);
            let b = render(ones, vec![b], 0, 20);
            for (i, sample) in both.iter().enumerate() {
                prop_assert!((sample - (a[i] + b[i])).abs() < 1e-4, "frame {} (#184)", i);
            }
        }

        #[test]
        fn playing_from_mid_note_sounds(clip in midi_clip(1..4), block in 0..12u64) {
            let seek = block * BLOCK as u64;
            prop_assume!(clip.notes.iter().any(|note| {
                clip.start + note.start <= seek
                    && seek + BLOCK as u64 <= clip.start + note.end.min(clip.length)
            }));
            let out = render(Instrument::new(InstrumentKind::Juno), vec![clip], seek, 2);
            prop_assert!(out.iter().any(|sample| *sample != 0.0), "silent (#185)");
        }

        #[test]
        fn yank_changes_nothing(
            clips in clips(),
            start in 0..3000u64,
            length in 1..2000u64,
            mut frames in vec(0..5000u64, 32),
        ) {
            let (mut session, _engine) = clip_session(clips);
            frames.extend([start, start + length - 1, start + length]);
            let before = hear(&session, &frames);
            session.cut(start..start + length, false);
            prop_assert_eq!(hear(&session, &frames), before);
        }

        #[test]
        fn cut_then_paste_restores(
            clips in clips(),
            start in 0..3000u64,
            length in 1..2000u64,
            mut frames in vec(0..5000u64, 32),
        ) {
            let (mut session, _engine) = clip_session(clips);
            frames.extend([start, start + length - 1, start + length]);
            let before = hear(&session, &frames);
            session.cut(start..start + length, true);
            session.paste(start);
            prop_assert_eq!(hear(&session, &frames), before);
        }

        #[test]
        fn undo_then_redo_restores(
            clips in clips(),
            edits in vec((0..3000u64, 1..2000u64, any::<bool>()), 1..8),
            frames in vec(0..5000u64, 32),
        ) {
            let (mut session, _engine) = clip_session(clips);
            let before = hear(&session, &frames);
            for &(start, length, paste) in &edits {
                match paste {
                    true => session.paste(start),
                    false => session.cut(start..start + length, true),
                }
            }
            let after = hear(&session, &frames);
            for _ in &edits {
                session.undo();
            }
            prop_assert_eq!(hear(&session, &frames), before);
            for _ in &edits {
                session.redo();
            }
            prop_assert_eq!(hear(&session, &frames), after);
        }

        #[test]
        fn cut_silences_only_the_range(
            clips in clips(),
            start in 0..3000u64,
            length in 1..2000u64,
            mut frames in vec(0..5000u64, 32),
        ) {
            let (mut session, _engine) = clip_session(clips);
            frames.extend([start.saturating_sub(1), start, start + length - 1, start + length]);
            let before = hear(&session, &frames);
            session.cut(start..start + length, true);
            let after = hear(&session, &frames);
            for ((at, before), after) in frames.iter().zip(before).zip(after) {
                match (start..start + length).contains(at) {
                    true => prop_assert!(after.is_empty()),
                    false => prop_assert_eq!(after, before),
                }
            }
        }
    }
}
