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

    // ---------------- bughunt ----------------

    fn energy(out: &[f32]) -> f32 {
        out.iter().map(|s| s * s).sum()
    }

    fn juno_track(clips: Vec<MidiClip>) -> Track {
        Track::new(TrackSource::Instrument {
            instrument: Instrument::new(InstrumentKind::Juno),
            clips,
        })
    }

    fn blocks(engine: &mut Engine, n: usize) -> Vec<f32> {
        let mut out = vec![0.0; n * BLOCK];
        for block in out.chunks_mut(BLOCK) {
            engine.process_block(block);
        }
        out
    }

    #[test]
    fn bug_undo_reverts_plugin_added_after_edit() {
        use crate::plugin::{Plugin, PluginKind};
        use crate::project::{Id, PluginSlot};
        let clip = MidiClip {
            start: 0,
            length: 1000,
            notes: vec![],
        };
        let (mut session, _engine) = session(vec![juno_track(vec![clip])]);
        session.cut(0..500, true);
        session.track_mut(0).plugins.push(PluginSlot {
            id: Id::unique(),
            plugin: Plugin::new(PluginKind::Lpf),
        });
        session.undo();
        assert_eq!(
            session.track(0).plugins.len(),
            1,
            "undoing the cut removed the plugin"
        );
    }

    #[test]
    fn bug_undo_while_playing_leaves_note_stuck() {
        let n = SR as u64;
        let clip = MidiClip {
            start: 0,
            length: 2 * n,
            notes: vec![Note {
                start: 0,
                end: 2 * n,
                note: 60,
            }],
        };
        let (mut session, mut engine) = session(vec![juno_track(vec![clip])]);
        session.cut(0..midi::Frame::MAX, true);
        session.paste(0);
        session.publish();
        session.toggle_play();
        blocks(&mut engine, 50);
        session.undo();
        session.publish();
        blocks(&mut engine, 1000);
        let tail = blocks(&mut engine, 10);
        assert_eq!(
            energy(&tail),
            0.0,
            "note removed by undo never got a note-off"
        );
    }

    #[test]
    fn bug_sampler_note_shorter_than_a_block_is_silent() {
        let clip = MidiClip {
            start: 0,
            length: 1000,
            notes: vec![Note {
                start: 0,
                end: 200,
                note: 60,
            }],
        };
        let out = render(Instrument::new(InstrumentKind::Sampler), vec![clip], 0, 4);
        assert!(
            energy(&out) > 0.0,
            "a 200-frame (4ms) sampler note made no sound"
        );
    }

    #[test]
    fn bug_juno_note_shorter_than_a_block_is_silent() {
        let clip = MidiClip {
            start: 0,
            length: 1000,
            notes: vec![Note {
                start: 0,
                end: 200,
                note: 60,
            }],
        };
        let out = render(Instrument::new(InstrumentKind::Juno), vec![clip], 0, 40);
        assert!(
            energy(&out) > 0.0,
            "a 200-frame (4ms) juno note made no sound"
        );
    }

    #[test]
    fn bug_delay_time_zero_delays_one_second() {
        use crate::audio::{Delay, DelayState};
        let ctx = Context::new(SR, 120.0);
        let mut delay = Delay::new();
        delay.delay_time.set(0.0);
        delay.feedback.set(0.0);
        delay.mix.set(1.0);
        let mut state = DelayState::new(48_000);
        let out: Vec<f32> = (0..48_001)
            .map(|i| delay.process(&mut state, &ctx, if i == 0 { 1.0 } else { 0.0 }))
            .collect();
        let echo = out.iter().position(|s| *s != 0.0);
        assert_eq!(echo, Some(0), "delay_time 0 echoes at frame {echo:?}");
    }

    #[test]
    fn bug_delay_time_zero_and_max_sound_the_same() {
        use crate::audio::{Delay, DelayState};
        let ctx = Context::new(SR, 120.0);
        let run = |time: f32| {
            let mut delay = Delay::new();
            delay.delay_time.set(time);
            delay.mix.set(1.0);
            let mut state = DelayState::new(48_000);
            (0..100_000)
                .map(|i| delay.process(&mut state, &ctx, if i == 0 { 1.0 } else { 0.0 }))
                .collect::<Vec<f32>>()
        };
        assert_ne!(
            run(0.0),
            run(1.0),
            "the delay knob's two ends are the same delay"
        );
    }

    fn wav(encoding: u16, bits: u16, extra_fmt: &[u8]) -> Vec<u8> {
        let mut fmt = Vec::new();
        fmt.extend(encoding.to_le_bytes());
        fmt.extend(1u16.to_le_bytes());
        fmt.extend(48_000u32.to_le_bytes());
        fmt.extend((48_000u32 * bits as u32 / 8).to_le_bytes());
        fmt.extend((bits / 8).to_le_bytes());
        fmt.extend(bits.to_le_bytes());
        fmt.extend(extra_fmt);
        let data = vec![0u8; bits as usize / 8 * 4];
        let mut out = b"RIFF".to_vec();
        out.extend(((4 + 8 + fmt.len() + 8 + data.len()) as u32).to_le_bytes());
        out.extend(b"WAVE");
        out.extend(b"fmt ");
        out.extend((fmt.len() as u32).to_le_bytes());
        out.extend(fmt);
        out.extend(b"data");
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(data);
        out
    }

    #[test]
    fn bug_load_wav_panics_on_24_bit() {
        let path = std::env::temp_dir().join("ledaw_bughunt_24.wav");
        std::fs::write(&path, wav(1, 24, &[])).unwrap();
        let loaded = std::panic::catch_unwind(|| AudioBuffer::load_wav(&path).is_ok());
        assert!(
            loaded.is_ok(),
            "picking a 24-bit wav in the sampler crashes the app"
        );
    }

    #[test]
    fn bug_load_wav_panics_on_extensible_16_bit() {
        let mut extensible = Vec::new();
        extensible.extend(22u16.to_le_bytes());
        extensible.extend(16u16.to_le_bytes());
        extensible.extend(4u32.to_le_bytes());
        extensible.extend([
            1, 0, 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71,
        ]);
        let path = std::env::temp_dir().join("ledaw_bughunt_ext.wav");
        std::fs::write(&path, wav(0xFFFE, 16, &extensible)).unwrap();
        let loaded = std::panic::catch_unwind(|| AudioBuffer::load_wav(&path).is_ok());
        assert_eq!(
            loaded.ok(),
            Some(true),
            "plain 16-bit PCM in WAVE_FORMAT_EXTENSIBLE is rejected"
        );
    }

    #[test]
    fn bug_juno_steals_releasing_voice_while_idle_voices_exist() {
        let ctx = Context::new(SR, 120.0);
        let juno = Juno::new();
        let run = |a: bool, b: bool| {
            let mut state = juno.new_state();
            let mut out = vec![0.0; BLOCK * 40];
            if a {
                state.note_on(60);
            }
            for block in out[..BLOCK * 20].chunks_mut(BLOCK) {
                juno.process(&mut state, &ctx, block);
            }
            if a {
                state.note_off(60);
            }
            if b {
                state.note_on(67);
            }
            for block in out[BLOCK * 20..].chunks_mut(BLOCK) {
                juno.process(&mut state, &ctx, block);
            }
            out
        };
        let both = run(true, true);
        let a = run(true, false);
        let b = run(false, true);
        let tail = BLOCK * 20..BLOCK * 30;
        let err: f32 = tail.clone().map(|i| (both[i] - (a[i] + b[i])).abs()).sum();
        assert!(
            err < 1e-3,
            "note 60's release tail was cut by note 67 (error {err})"
        );
    }

    #[test]
    fn bug_sampler_drops_ninth_note() {
        let ctx = Context::new(SR, 120.0);
        let sampler = Sampler::new(AudioBuffer {
            samples: vec![1.0; 1000],
            sample_rate: SR,
        });
        let mut state = sampler.new_state();
        for note in 60..68 {
            state.note_on(note);
        }
        let mut eight = vec![0.0; BLOCK];
        sampler.process(&mut state, &ctx, &mut eight);
        let mut state = sampler.new_state();
        for note in 60..69 {
            state.note_on(note);
        }
        let mut nine = vec![0.0; BLOCK];
        sampler.process(&mut state, &ctx, &mut nine);
        assert_ne!(
            eight, nine,
            "the 9th simultaneous sampler note is silently dropped"
        );
    }

    fn app_keys(app: &mut App, keys: &[crate::input::Key]) {
        for &key in keys {
            app.handle_input(Input::Press {
                key,
                mods: Mods::None,
            });
            app.handle_input(Input::Release {
                key,
                mods: Mods::None,
            });
        }
    }

    fn covered(session: &Session) -> Vec<(midi::Frame, midi::Frame)> {
        let TrackSource::Instrument { clips, .. } = &session.track(0).source else {
            unreachable!()
        };
        let mut spans: Vec<_> = clips
            .iter()
            .map(|c| (c.start, c.start + c.length))
            .collect();
        spans.sort();
        spans
    }

    #[test]
    fn bug_dl_deletes_two_cells() {
        use crate::input::Key;
        let step = midi::beats_to_frames(4.0, 120.0, SR);
        let clip = MidiClip {
            start: 0,
            length: 4 * step,
            notes: vec![],
        };
        let (session, _engine) = session(vec![juno_track(vec![clip])]);
        let mut app = App::new(session, Icons::default());
        app_keys(&mut app, &[Key::D, Key::L]);
        assert_eq!(
            covered(&app.session),
            vec![(step, 4 * step)],
            "vim's dl deletes one cell"
        );
    }

    #[test]
    fn bug_dh_deletes_two_cells() {
        use crate::input::Key;
        let step = midi::beats_to_frames(4.0, 120.0, SR);
        let clip = MidiClip {
            start: 0,
            length: 4 * step,
            notes: vec![],
        };
        let (session, _engine) = session(vec![juno_track(vec![clip])]);
        let mut app = App::new(session, Icons::default());
        app_keys(&mut app, &[Key::L, Key::L, Key::D, Key::H]);
        assert_eq!(
            covered(&app.session),
            vec![(0, step), (2 * step, 4 * step)],
            "vim's dh deletes only the cell before the cursor"
        );
    }

    #[test]
    fn bug_tap_within_one_frame_records_silent_note() {
        let (mut session, mut engine) = session(vec![juno_track(vec![])]);
        session.toggle_record();
        blocks(&mut engine, 4);
        session.note_on(60);
        session.note_off(60);
        blocks(&mut engine, 4);
        session.toggle_record();
        let TrackSource::Instrument { clips, .. } = &session.track(0).source else {
            unreachable!()
        };
        let note = clips[0].notes[0];
        assert!(
            note.start < note.end,
            "recorded {note:?}, which never plays back"
        );
    }

    #[test]
    fn bug_e_lands_after_the_clip() {
        use crate::input::Key;
        let step = midi::beats_to_frames(4.0, 120.0, SR);
        let clip = MidiClip {
            start: 0,
            length: 2 * step,
            notes: vec![],
        };
        let (session, _engine) = session(vec![juno_track(vec![clip])]);
        let mut app = App::new(session, Icons::default());
        app_keys(&mut app, &[Key::E]);
        assert_eq!(
            app.timeline.cursor, step,
            "vim's e lands on the last cell of the word"
        );
    }

    #[test]
    fn bug_zoom_in_loses_the_cursor() {
        use crate::input::Key;
        let (session, _engine) = session(vec![juno_track(vec![])]);
        let mut app = App::new(session, Icons::default());
        app_keys(&mut app, &[Key::L, Key::L, Key::RightBracket]);
        let beat = midi::frames_to_beats(app.timeline.cursor, 120.0, SR);
        let frame = app.timeline.frame;
        assert!(
            frame.left() <= beat && beat < frame.right(),
            "cursor at beat {beat} is outside the view {}..{}",
            frame.left(),
            frame.right()
        );
    }

    #[test]
    fn bug_delay_feedback_at_max_grows_without_bound() {
        use crate::plugin::{Plugin, PluginKind};
        let ctx = Context::new(SR, 120.0);
        let mut plugin = Plugin::new(PluginKind::Delay);
        for _ in 0..10 {
            plugin.handle_input(Input::Turn { knob: 1, delta: 1 });
        }
        let mut state = plugin.new_state();
        let mut peak = 0.0f32;
        let mut buf = vec![0.0; BLOCK];
        for b in 0..(30 * SR as usize / BLOCK) {
            for (i, s) in buf.iter_mut().enumerate() {
                *s = if (b * BLOCK + i) % 12_000 < 6_000 {
                    0.5
                } else {
                    -0.5
                };
            }
            plugin.process(&mut state, &ctx, &mut buf);
            peak = buf.iter().fold(peak, |p, s| p.max(s.abs()));
        }
        assert!(
            peak < 2.0,
            "30s of a 0.5 square through delay at max feedback peaks at {peak}"
        );
    }

    proptest! {
        #[test]
        fn sampler_engine_matches_oracle(
            clips in vec((0..3000u64, 1..3000u64, vec((0..3000u64, 1..2000u64), 0..3)), 1..4),
            block in prop_oneof![Just(64usize), Just(256), Just(1000)],
            seek_blocks in 0..8u64,
        ) {
            let mut pitch = 50u8;
            let clips: Vec<MidiClip> = clips
                .into_iter()
                .map(|(start, length, notes)| MidiClip {
                    start,
                    length,
                    notes: notes
                        .into_iter()
                        .map(|(start, len)| {
                            pitch += 1;
                            Note { start, end: start + len, note: pitch }
                        })
                        .collect(),
                })
                .collect();
            let ones = Instrument::Sampler(
                Sampler::new(AudioBuffer { samples: vec![1.0; 10 * SR as usize], sample_rate: SR }),
                SamplerUi::new(),
            );
            let seek = seek_blocks * block as u64;
            let (mut session, mut engine) = session(vec![Track::new(TrackSource::Instrument {
                instrument: ones,
                clips: clips.clone(),
            })]);
            session.set_playhead(seek);
            session.toggle_play();
            let mut out = vec![0.0; block * 12];
            for chunk in out.chunks_mut(block) {
                engine.process_block(chunk);
            }
            for (b, chunk) in out.chunks(block).enumerate() {
                let (s, e) = (seek + (b * block) as u64, seek + ((b + 1) * block) as u64);
                let mut expected = 0.0;
                for clip in &clips {
                    for note in &clip.notes {
                        let onset = clip.start + note.start;
                        let release = clip.start + note.end.min(clip.length);
                        if onset >= release {
                            continue;
                        }
                        let on_at = if onset < seek { seek } else { onset };
                        let on_block = (on_at - seek) / block as u64;
                        let off_block = if release <= seek { 0 } else { (release - seek) / block as u64 };
                        let b = b as u64;
                        if onset < seek && release <= seek {
                            continue;
                        }
                        if on_block <= b && b < off_block {
                            expected += 1.0;
                        }
                    }
                }
                let _ = (s, e);
                for (i, sample) in chunk.iter().enumerate() {
                    prop_assert!((sample - expected).abs() < 1e-4, "block {} frame {}: got {}, oracle {}", b, i, sample, expected);
                }
            }
        }
    }

    // Copy of the quadrature logic in firmware/src/main.rs.
    fn firmware_encoder(readings: &[usize]) -> Vec<i16> {
        const STEP: [i32; 16] = [0, -1, 1, 0, 1, 0, 0, -1, -1, 0, 0, 1, 0, 1, -1, 0];
        let (mut ab, mut steps) = (0usize, 0i32);
        let mut reports = Vec::new();
        for &now in readings {
            steps += STEP[ab << 2 | now];
            ab = now;
            reports.push(steps.div_euclid(4) as i16);
        }
        reports
    }

    #[test]
    fn bug_encoder_bounce_at_rest_sends_turns() {
        for rest in [0b00, 0b11] {
            let mut readings = vec![rest; 10];
            let neighbour = rest ^ 0b01;
            readings.extend([neighbour, rest, neighbour, rest]);
            readings.extend(vec![rest; 10]);
            let reports = firmware_encoder(&readings);
            let mut turns = Vec::new();
            for pair in reports.windows(2) {
                if pair[1] != pair[0] {
                    turns.push(pair[1].wrapping_sub(pair[0]));
                }
            }
            assert!(
                turns.is_empty(),
                "contact bounce at rest state {rest:02b} sends turns {turns:?}"
            );
        }
    }

    #[test]
    fn bug_audio_recording_previews_midi_notes() {
        let (mut session, _engine) =
            session(vec![Track::new(TrackSource::Audio { clips: vec![] })]);
        session.toggle_record();
        session.note_on(60);
        assert_eq!(
            session.recording_preview_notes().count(),
            0,
            "keys played while recording audio draw red MIDI notes that are then thrown away"
        );
    }

    #[test]
    #[ignore]
    fn perf_idle_tracks() {
        use crate::plugin::{Plugin, PluginKind};
        use crate::project::{Id, PluginSlot};
        for (name, make) in [
            ("juno", (|| juno_track(vec![])) as fn() -> Track),
            ("sampler", sampler_track as fn() -> Track),
            ("audio+3 plugins", || {
                let mut t = Track::new(TrackSource::Audio { clips: vec![] });
                for kind in [PluginKind::Lpf, PluginKind::Delay, PluginKind::Flanger] {
                    t.plugins.push(PluginSlot {
                        id: Id::unique(),
                        plugin: Plugin::new(kind),
                    });
                }
                t
            }),
        ] {
            let (_session, mut engine) = session(vec![make()]);
            let seconds = 10;
            let t = std::time::Instant::now();
            blocks(&mut engine, seconds * SR as usize / BLOCK);
            let per_second = t.elapsed().as_secs_f64() / seconds as f64;
            eprintln!(
                "PERF {name}: {:.2}% of one core per idle track",
                per_second * 100.0
            );
        }
    }

    #[test]
    fn bug_sampler_pitch_drifts_late_in_long_samples() {
        let ctx = Context::new(SR, 120.0);
        let len = 4_000_000;
        let sampler = Sampler::new(AudioBuffer {
            samples: (0..len).map(|i| i as f32).collect(),
            sample_rate: SR,
        });
        let mut state = sampler.new_state();
        state.note_on(61);
        let increment = (1.0f64 / 12.0).exp2();
        let mut out = vec![0.0; BLOCK];
        let mut worst_cents = 0.0f64;
        let mut frame = 0usize;
        let mut last = (0usize, 0.0f64);
        for _ in 0..(3_000_000 / BLOCK) {
            sampler.process(&mut state, &ctx, &mut out);
            frame += BLOCK;
            let position = out[BLOCK - 1] as f64;
            if frame % (SR as usize) < BLOCK && frame > SR as usize {
                let rate = (position - last.1) / (frame - last.0) as f64;
                worst_cents = worst_cents.max((1200.0 * (rate / increment).log2()).abs());
                last = (frame, position);
            } else if last.0 == 0 {
                last = (frame, position);
            }
        }
        assert!(
            worst_cents < 5.0,
            "a sampler note drifts {worst_cents:.1} cents out of tune within a minute"
        );
    }

    #[test]
    #[ignore]
    fn lpf_corner() {
        use crate::audio::{Lpf, LpfState};
        let ctx = Context::new(SR, 120.0);
        for cutoff in [500.0f32, 1000.0, 2000.0, 5000.0] {
            for res in [0.0f32, 0.5] {
                let gain = |freq: f32| {
                    let mut lpf = Lpf::new();
                    lpf.cutoff.set(cutoff);
                    lpf.resonance.set(res);
                    let mut state = LpfState::default();
                    let mut peak = 0.0f32;
                    for i in 0..(SR as usize / 2) {
                        let x = 0.01 * (2.0 * std::f32::consts::PI * freq * i as f32 / SR).sin();
                        let y = lpf.process(&mut state, &ctx, x);
                        if i > SR as usize / 4 {
                            peak = peak.max(y.abs());
                        }
                    }
                    peak / 0.01
                };
                let pass = gain(20.0);
                let mut f = 20.0f32;
                while gain(f) > pass * 0.7071 && f < 20_000.0 {
                    f *= 1.05;
                }
                eprintln!(
                    "CORNER cutoff {cutoff} res {res}: passband {pass:.2}x, -3dB at {f:.0}Hz"
                );
            }
        }
    }

    #[test]
    fn bug_edits_and_stops_click() {
        let jump = |out: &[f32]| {
            out.windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0f32, f32::max)
        };
        let sine: Vec<f32> = (0..SR as usize * 4)
            .map(|i| (2.0 * std::f32::consts::PI * 220.0 * i as f32 / SR).sin() * 0.8)
            .collect();
        let smooth = jump(&sine);
        let mut report = Vec::new();

        let (mut sess, mut engine) = session(vec![Track::new(TrackSource::Audio {
            clips: vec![AudioClip::new(
                0,
                AudioBuffer {
                    samples: sine.clone(),
                    sample_rate: SR,
                },
            )],
        })]);
        sess.toggle_play();
        let mut out = blocks(&mut engine, 40);
        sess.toggle_play();
        out.extend(blocks(&mut engine, 4));
        report.push(("stop during an audio clip", jump(&out)));

        let (mut sess, mut engine) = session(vec![Track::new(TrackSource::Audio {
            clips: vec![AudioClip::new(
                0,
                AudioBuffer {
                    samples: sine.clone(),
                    sample_rate: SR,
                },
            )],
        })]);
        sess.cut(10_037..20_011, true);
        sess.publish();
        sess.toggle_play();
        report.push((
            "cut in the middle of an audio clip",
            jump(&blocks(&mut engine, 100)),
        ));

        let sampler = Sampler::new(AudioBuffer {
            samples: sine.clone(),
            sample_rate: SR,
        });
        let ctx = Context::new(SR, 120.0);
        let mut state = sampler.new_state();
        state.note_on(60);
        let mut out = vec![0.0; BLOCK * 20];
        for (b, block) in out.chunks_mut(BLOCK).enumerate() {
            if b == 10 {
                state.note_off(60);
            }
            sampler.process(&mut state, &ctx, block);
        }
        report.push(("sampler note-off", jump(&out)));

        let bad: Vec<_> = report.iter().filter(|(_, j)| *j > 4.0 * smooth).collect();
        assert!(
            bad.is_empty(),
            "steady sine steps at most {smooth:.3} per sample, but: {bad:?}"
        );
    }

    #[test]
    fn bug_lpf_cutoff_zero_holds_dc() {
        use crate::audio::{Lpf, LpfState};
        let ctx = Context::new(SR, 120.0);
        let mut lpf = Lpf::new();
        let mut state = LpfState::default();
        for i in 0..1000 {
            lpf.process(&mut state, &ctx, if i % 200 < 100 { 0.8 } else { -0.8 });
        }
        lpf.cutoff.set(0.0);
        let mut last = 0.0;
        for _ in 0..(SR as usize) {
            last = lpf.process(&mut state, &ctx, 0.0);
        }
        assert!(
            last.abs() < 1e-3,
            "after cutoff -> 0 and 1s of silence the LPF still outputs DC {last}"
        );
    }

    fn press(app: &mut App, key: crate::input::Key, mods: Mods) {
        app.handle_input(Input::Press { key, mods });
    }
    fn release(app: &mut App, key: crate::input::Key) {
        app.handle_input(Input::Release {
            key,
            mods: Mods::None,
        });
    }
    fn tap(app: &mut App, engine: &mut Engine, key: crate::input::Key, mods: Mods) {
        press(app, key, mods);
        release(app, key);
        blocks(engine, 1);
    }
    fn midi_clips(session: &Session, track: usize) -> Vec<MidiClip> {
        match &session.track(track).source {
            TrackSource::Instrument { clips, .. } => clips.clone(),
            TrackSource::Audio { .. } => vec![],
        }
    }

    #[test]
    fn scenario_record_undo_redo_yank_paste() {
        use crate::input::Key::*;
        let (sess, mut engine) = session(vec![sampler_track()]);
        let mut app = App::new(sess, Icons::default());
        tap(&mut app, &mut engine, R, Mods::None);
        tap(&mut app, &mut engine, I, Mods::None);
        press(&mut app, A, Mods::None);
        blocks(&mut engine, 20);
        release(&mut app, A);
        blocks(&mut engine, 5);
        tap(&mut app, &mut engine, Escape, Mods::None);
        tap(&mut app, &mut engine, R, Mods::None);
        let take = midi_clips(&app.session, 0);
        assert_eq!(take.len(), 1, "one take recorded");
        assert_eq!(take[0].notes.len(), 1);
        assert_eq!(take[0].notes[0].note, 48);

        tap(&mut app, &mut engine, U, Mods::None);
        assert!(midi_clips(&app.session, 0).is_empty(), "u removes the take");
        tap(&mut app, &mut engine, U, Mods::Shift);
        assert_eq!(midi_clips(&app.session, 0).len(), 1, "U brings it back");

        tap(&mut app, &mut engine, Backspace, Mods::None);
        tap(&mut app, &mut engine, Y, Mods::None);
        tap(&mut app, &mut engine, Y, Mods::None);
        tap(&mut app, &mut engine, O, Mods::None);
        tap(&mut app, &mut engine, J, Mods::None);
        assert_eq!(app.session.active_track, 1);
        tap(&mut app, &mut engine, P, Mods::None);
        let pasted = midi_clips(&app.session, 1);
        assert_eq!(pasted.len(), 1, "yy then p on a new track copies the take");
        assert_eq!(pasted[0].start, 0, "pasted at the cursor (0)");
        assert_eq!(pasted[0].notes[0].start, take[0].notes[0].start);

        tap(&mut app, &mut engine, Minus, Mods::None);
        assert_eq!(app.session.track_count(), 1);
        tap(&mut app, &mut engine, U, Mods::None);
        assert_eq!(app.session.track_count(), 2, "u restores the deleted track");
        assert_eq!(midi_clips(&app.session, 1).len(), 1);
    }

    #[test]
    fn engine_thread_with_random_keys() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let (sess, mut engine) = session(vec![juno_track(vec![MidiClip {
            start: 0,
            length: SR as u64 * 4,
            notes: vec![Note {
                start: 0,
                end: SR as u64 * 2,
                note: 60,
            }],
        }])]);
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        let audio = std::thread::spawn(move || {
            let mut out = vec![0.0; 128];
            let mut n = 0u64;
            while !stop2.load(Ordering::Relaxed) {
                engine.process_block(&mut out);
                assert!(out.iter().all(|s| s.is_finite()));
                n += 1;
            }
            n
        });
        let mut app = App::new(sess, Icons::default());
        let mut rng = 0x9E37_79B9_7F4A_7C15u64;
        let mut held = std::collections::HashSet::new();
        for _ in 0..200_000 {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            let key = POLL_KEYS[(rng % POLL_KEYS.len() as u64) as usize];
            let mods = [Mods::None, Mods::Shift][(rng >> 20) as usize % 2];
            let input = match (rng >> 32) % 3 {
                0 if held.insert(key) => Input::Press { key, mods },
                1 if held.remove(&key) => Input::Release { key, mods },
                _ => Input::Turn {
                    knob: (rng >> 40) as usize % 4,
                    delta: 1,
                },
            };
            app.handle_input(input);
            assert!(app.session.active_track < app.session.track_count());
        }
        stop.store(true, Ordering::Relaxed);
        let blocks = audio.join().expect("audio thread panicked");
        assert!(blocks > 0);
    }

    #[test]
    fn bug_two_keys_same_pitch_record_one_note() {
        use crate::input::Key::*;
        let (sess, mut engine) = session(vec![sampler_track()]);
        let mut app = App::new(sess, Icons::default());
        tap(&mut app, &mut engine, R, Mods::None);
        tap(&mut app, &mut engine, I, Mods::None);
        press(&mut app, K, Mods::None);
        blocks(&mut engine, 10);
        tap(&mut app, &mut engine, LeftShift, Mods::None);
        press(&mut app, A, Mods::None);
        blocks(&mut engine, 10);
        release(&mut app, K);
        blocks(&mut engine, 10);
        release(&mut app, A);
        blocks(&mut engine, 10);
        tap(&mut app, &mut engine, Escape, Mods::None);
        tap(&mut app, &mut engine, R, Mods::None);
        let notes: Vec<_> = midi_clips(&app.session, 0)
            .iter()
            .flat_map(|c| c.notes.clone())
            .collect();
        assert_eq!(
            notes.len(),
            2,
            "K (60) and shifted A (60) overlap; recorded {notes:?}"
        );
    }

    #[test]
    fn plugin_corners_decay() {
        use crate::plugin::{LIST, Plugin, PluginKind};
        let mut failures = Vec::new();
        for sr in [44_100.0f32, 48_000.0] {
            let ctx = Context::new(sr, 120.0);
            for kind in LIST {
                let knobs = match kind {
                    PluginKind::Flanger => 4,
                    _ => 3,
                };
                for corner in 0..(1u32 << knobs) {
                    let mut plugin = Plugin::new(kind);
                    for knob in 0..knobs {
                        let delta = if corner >> knob & 1 == 1 { 1 } else { -1 };
                        for _ in 0..12 {
                            plugin.handle_input(Input::Turn {
                                knob: knob as usize,
                                delta,
                            });
                        }
                    }
                    let known = match kind {
                        PluginKind::Delay => corner >> 1 & 1 == 1,
                        PluginKind::Lpf => corner >> 2 & 1 == 0,
                        PluginKind::Flanger => false,
                    };
                    if known {
                        continue;
                    }
                    let mut state = plugin.new_state();
                    let mut buf = vec![0.0f32; BLOCK];
                    let mut x = 12345u32;
                    let mut peak = 0.0f32;
                    for _ in 0..(sr as usize / BLOCK) {
                        for s in buf.iter_mut() {
                            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
                            *s = (x >> 8) as f32 / (1u32 << 24) as f32 * 1.6 - 0.8;
                        }
                        plugin.process(&mut state, &ctx, &mut buf);
                        peak = buf.iter().fold(peak, |p, s| p.max(s.abs()));
                    }
                    let mut tail = 0.0f32;
                    for b in 0..(10 * sr as usize / BLOCK) {
                        buf.fill(0.0);
                        plugin.process(&mut state, &ctx, &mut buf);
                        if b > 9 * sr as usize / BLOCK {
                            tail = buf.iter().fold(tail, |p, s| p.max(s.abs()));
                        }
                    }
                    if !peak.is_finite() || peak > 4.0 || tail > 1e-3 {
                        failures.push(format!("{} sr {sr} corner {corner:0w$b}: peak {peak:.2}, tail after 9s {tail:.4}", kind.name(), w = knobs));
                    }
                }
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }

    #[test]
    fn juno_pitch_is_in_tune() {
        for sr in [44_100.0f32, 48_000.0] {
            let ctx = Context::new(sr, 120.0);
            let juno = Juno::new();
            for (note, hz) in [(69u8, 440.0f64), (57, 220.0), (81, 880.0)] {
                let mut state = juno.new_state();
                state.note_on(note);
                let mut out = vec![0.0; 3 * sr as usize];
                for block in out.chunks_mut(BLOCK) {
                    juno.process(&mut state, &ctx, block);
                }
                let tail = &out[sr as usize..];
                let ups: Vec<usize> = (1..tail.len())
                    .filter(|&i| tail[i - 1] < 0.0 && tail[i] >= 0.0)
                    .collect();
                let measured =
                    (ups.len() - 1) as f64 * sr as f64 / (ups[ups.len() - 1] - ups[0]) as f64;
                let cents = 1200.0 * (measured / hz).log2();
                assert!(
                    cents.abs() < 3.0,
                    "note {note} at {sr}: {measured:.2}Hz, {cents:.1} cents"
                );
            }
        }
    }

    #[test]
    #[ignore]
    fn levels() {
        let ctx = Context::new(SR, 120.0);
        let juno = Juno::new();
        for chord in [&[60u8][..], &[60, 64, 67], &[48, 60, 64, 67, 72]] {
            let mut state = juno.new_state();
            for &n in chord {
                state.note_on(n);
            }
            let mut out = vec![0.0; SR as usize];
            for block in out.chunks_mut(BLOCK) {
                juno.process(&mut state, &ctx, block);
            }
            let peak = out.iter().fold(0.0f32, |p, s| p.max(s.abs()));
            eprintln!("LEVEL juno {chord:?}: peak {peak:.2}");
        }
        let sampler = Sampler::default();
        for chord in [&[60u8][..], &[60, 64, 67]] {
            let mut state = sampler.new_state();
            for &n in chord {
                state.note_on(n);
            }
            let mut out = vec![0.0; 4 * SR as usize];
            for block in out.chunks_mut(BLOCK) {
                sampler.process(&mut state, &ctx, block);
            }
            let peak = out.iter().fold(0.0f32, |p, s| p.max(s.abs()));
            eprintln!("LEVEL sampler {chord:?}: peak {peak:.2}");
        }
        use crate::audio::{Lpf, LpfState};
        for freq in [50.0f32, 500.0, 5000.0, 10000.0] {
            let lpf = Lpf::new();
            let mut state = LpfState::default();
            let mut peak = 0.0f32;
            for i in 0..(SR as usize) {
                let x = 0.1 * (2.0 * std::f32::consts::PI * freq * i as f32 / SR).sin();
                let y = lpf.process(&mut state, &ctx, x);
                if i > SR as usize / 2 {
                    peak = peak.max(y.abs());
                }
            }
            eprintln!("LEVEL lpf default gain at {freq}Hz: {:.2}x", peak / 0.1);
        }
    }

    #[test]
    fn audio_and_plugins_are_block_size_invariant() {
        use crate::plugin::{Plugin, PluginKind};
        use crate::project::{Id, PluginSlot};
        let run = |block: usize| {
            let samples: Vec<f32> = (0..20_000)
                .map(|i| ((i * 7919) % 200) as f32 / 100.0 - 1.0)
                .collect();
            let mut track = Track::new(TrackSource::Audio {
                clips: vec![AudioClip::new(
                    300,
                    AudioBuffer {
                        samples,
                        sample_rate: 44_100.0,
                    },
                )],
            });
            for kind in [PluginKind::Lpf, PluginKind::Delay, PluginKind::Flanger] {
                track.plugins.push(PluginSlot {
                    id: Id::unique(),
                    plugin: Plugin::new(kind),
                });
            }
            let (mut session, mut engine) = session(vec![track]);
            session.toggle_play();
            let mut out = vec![0.0; 64 * 1000];
            for chunk in out.chunks_mut(block) {
                engine.process_block(chunk);
            }
            out
        };
        assert_eq!(run(64), run(1000));
    }

    proptest! {
        #[test]
        fn bug_hunt_random_keys_then_stop_is_silent(clips in clips(), inputs in vec(input(), 0..200)) {
            use crate::input::Key;
            let (session, mut engine) = clip_session(clips);
            let mut app = App::new(session, Icons::default());
            let mut held = std::collections::HashSet::new();
            for input in inputs {
                match input {
                    Input::Press { key, .. } if !held.insert(key) => continue,
                    Input::Release { key, .. } if !held.remove(&key) => continue,
                    _ => {}
                }
                app.handle_input(input);
                engine.process_block(&mut [0.0; 64]);
            }
            for key in held {
                app.handle_input(Input::Release { key, mods: Mods::None });
            }
            app.handle_input(Input::Press { key: Key::Escape, mods: Mods::None });
            if app.session.playing {
                app.session.toggle_play();
            }
            app.session.publish();
            prop_assert!(app.session.active_track < app.session.track_count());
            let mut out = vec![0.0; BLOCK];
            for _ in 0..(3 * SR as usize / BLOCK) {
                engine.process_block(&mut out);
                prop_assert!(out.iter().all(|s| s.is_finite()));
            }
            let delays = app.session.tracks().iter().any(|t| !t.plugins.is_empty());
            prop_assert!(delays || energy(&out) == 0.0, "still sounding 3s after stop");
        }

        #[test]
        fn bug_hunt_undo_everything_restores_start(clips in clips(), inputs in vec(input(), 0..300), frames in vec(0..400_000u64, 32)) {
            let (session, mut engine) = clip_session(clips);
            let before = hear(&session, &frames);
            let mut app = App::new(session, Icons::default());
            let mut held = std::collections::HashSet::new();
            for input in inputs {
                match input {
                    Input::Press { key, .. } if !held.insert(key) => continue,
                    Input::Release { key, .. } if !held.remove(&key) => continue,
                    _ => {}
                }
                app.handle_input(input);
                engine.process_block(&mut [0.0; 64]);
            }
            if app.session.recording {
                app.session.toggle_record();
            }
            for _ in 0..1000 {
                app.session.redo();
            }
            let after = hear(&app.session, &frames);
            let after_tracks = app.session.track_count();
            for _ in 0..1000 {
                app.session.undo();
            }
            prop_assert_eq!(app.session.track_count(), 1);
            prop_assert_eq!(hear(&app.session, &frames), before);
            for _ in 0..1000 {
                app.session.redo();
            }
            prop_assert_eq!(app.session.track_count(), after_tracks);
            prop_assert_eq!(hear(&app.session, &frames), after);
        }

        #[test]
        fn recorded_take_plays_back_like_it_was_played(
            events in vec((0..6usize, 60..66u8), 0..30),
            record_from in 0..5usize,
        ) {
            let ones = Instrument::Sampler(
                Sampler::new(AudioBuffer { samples: vec![1.0; 10 * SR as usize], sample_rate: SR }),
                SamplerUi::new(),
            );
            let (mut session, mut engine) = session(vec![Track::new(TrackSource::Instrument {
                instrument: ones,
                clips: vec![],
            })]);
            session.toggle_play();
            blocks(&mut engine, record_from);
            let start = session.playhead();
            session.toggle_record();
            let mut live = Vec::new();
            let mut held = std::collections::HashSet::new();
            for (wait, pitch) in events {
                live.extend(blocks(&mut engine, wait));
                match held.insert(pitch) {
                    true => session.note_on(pitch),
                    false => {
                        held.remove(&pitch);
                        session.note_off(pitch);
                    }
                }
            }
            live.extend(blocks(&mut engine, 2));
            session.toggle_record();
            for pitch in held {
                session.note_off(pitch);
            }
            blocks(&mut engine, 2);
            session.publish();
            session.set_playhead(start);
            session.toggle_play();
            let played = blocks(&mut engine, live.len() / BLOCK);
            prop_assert_eq!(played, live);
        }

        #[test]
        fn bug_hunt_rich_project_random_keys(inputs in vec(input(), 0..600), seed_clips in midi_clip(1..6)) {
            use crate::plugin::{Plugin, PluginKind};
            use crate::project::{Id, PluginSlot};
            let slot = |kind| PluginSlot { id: Id::unique(), plugin: Plugin::new(kind) };
            let mut juno = juno_track(vec![seed_clips.clone()]);
            juno.plugins.push(slot(PluginKind::Lpf));
            let mut sampler = sampler_track();
            if let TrackSource::Instrument { clips, .. } = &mut sampler.source {
                clips.push(seed_clips);
            }
            sampler.plugins.push(slot(PluginKind::Flanger));
            let mut audio = Track::new(TrackSource::Audio {
                clips: vec![AudioClip::new(100, AudioBuffer { samples: (0..30_000).map(|i| (i as f32 * 0.03).sin()).collect(), sample_rate: 44_100.0 })],
            });
            audio.plugins.push(slot(PluginKind::Delay));
            audio.plugins.push(slot(PluginKind::Lpf));
            let (session, mut engine) = session(vec![juno, sampler, audio]);
            let mut app = App::new(session, Icons::default());
            let mut held = std::collections::HashSet::new();
            let mut out = vec![0.0; 128];
            for input in inputs {
                match input {
                    Input::Press { key, .. } if !held.insert(key) => continue,
                    Input::Release { key, .. } if !held.remove(&key) => continue,
                    _ => {}
                }
                app.handle_input(input);
                engine.process_block(&mut out);
                prop_assert!(out.iter().all(|s| s.is_finite()));
                prop_assert!(app.session.active_track < app.session.track_count());
            }
        }

        #[test]
        fn audio_clip_engine_matches_oracle(
            len in 1..20_000usize,
            start in 0..5_000u64,
            seek in 0..8_000u64,
            rate in prop_oneof![Just(SR), Just(44_100.0f32), Just(96_000.0)],
            seed in any::<u64>(),
        ) {
            let mut x = seed | 1;
            let samples: Vec<f32> = (0..len).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x % 2001) as f32 / 1000.0 - 1.0 }).collect();
            let clip = AudioClip::new(start, AudioBuffer { samples: samples.clone(), sample_rate: rate });
            let end = clip.end(SR);
            let (mut a, mut ea) = session(vec![Track::new(TrackSource::Audio { clips: vec![clip.clone()] })]);
            a.set_playhead(seek);
            a.toggle_play();
            let out = blocks(&mut ea, 100);
            for (i, got) in out.iter().enumerate() {
                let f = seek + i as u64;
                let expected = if f >= start && f < end {
                    let idx = ((f - start) as f64 * rate as f64 / SR as f64).floor() as usize;
                    samples.get(idx).copied().unwrap_or(0.0)
                } else {
                    0.0
                };
                prop_assert_eq!(*got, expected, "frame {} (clip {}..{}, rate {})", f, start, end, rate);
            }
            let other = AudioClip::new(start / 2, AudioBuffer { samples: samples.iter().rev().copied().collect(), sample_rate: SR });
            let (mut b, mut eb) = session(vec![Track::new(TrackSource::Audio { clips: vec![other.clone()] })]);
            b.set_playhead(seek);
            b.toggle_play();
            let other_out = blocks(&mut eb, 100);
            let (mut both, mut eboth) = session(vec![
                Track::new(TrackSource::Audio { clips: vec![clip] }),
                Track::new(TrackSource::Audio { clips: vec![other] }),
            ]);
            both.set_playhead(seek);
            both.toggle_play();
            let mixed = blocks(&mut eboth, 100);
            for i in 0..mixed.len() {
                prop_assert!((mixed[i] - (out[i] + other_out[i])).abs() < 1e-6, "mix frame {}", i);
            }
        }

        #[test]
        fn edits_only_touch_the_active_track(
            a in clips(), b in clips(),
            ops in vec((0..3000u64, 1..2000u64, 0..3u8), 1..10),
            frames in vec(0..5000u64, 32),
        ) {
            let track = |clips: Clips| Track::new(match clips {
                Clips::Midi(clips) => TrackSource::Instrument { instrument: Instrument::new(InstrumentKind::Sampler), clips },
                Clips::Audio(clips) => TrackSource::Audio { clips },
            });
            let (mut sess, _engine) = session(vec![track(a), track(b)]);
            let before = hear(&sess, &frames);
            sess.set_active_track(1);
            for (start, len, op) in ops {
                match op {
                    0 => sess.cut(start..start + len, true),
                    1 => sess.cut(start..start + len, false),
                    _ => sess.paste(start),
                }
            }
            prop_assert_eq!(hear(&sess, &frames), before);
        }

        #[test]
        fn bug_hunt_plugins_stay_finite(
            turns in vec((0..4usize, prop_oneof![Just(-1i16), Just(1)]), 0..80),
            kind in 0..3usize,
            sr in prop_oneof![Just(44_100.0f32), Just(48_000.0)],
        ) {
            use crate::plugin::{LIST, Plugin};
            let ctx = Context::new(sr, 120.0);
            let mut plugin = Plugin::new(LIST[kind]);
            for (knob, delta) in turns {
                plugin.handle_input(Input::Turn { knob, delta });
            }
            let mut state = plugin.new_state();
            let mut buf = vec![0.0f32; BLOCK];
            for b in 0..400 {
                for (i, s) in buf.iter_mut().enumerate() {
                    *s = (((b * BLOCK + i) * 7919 % 200) as f32 / 100.0) - 1.0;
                }
                plugin.process(&mut state, &ctx, &mut buf);
                prop_assert!(buf.iter().all(|s| s.is_finite() && s.abs() < 100.0), "blew up at block {}", b);
            }
        }
    }
}
