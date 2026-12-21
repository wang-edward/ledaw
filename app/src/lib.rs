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
    use proptest::collection::vec;
    use proptest::prelude::*;
    use proptest::sample::select;

    use crate::audio::{AudioBuffer, Context};
    use crate::engine::Engine;
    use crate::input::{Input, Mods, POLL_KEYS};
    use crate::instrument::june::June;
    use crate::instrument::sampler::Sampler;
    use crate::instrument::{Instrument, InstrumentKind};
    use crate::midi;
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
        let synth = June::new();
        let mut state = synth.new_state();
        let mut out = vec![0.0; BLOCK];

        state.note_on(69);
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

        state.note_on(60, 0);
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
    fn clip_notes_are_sample_accurate() {
        use crate::midi::Note;

        let sampler = Sampler::new(AudioBuffer {
            samples: vec![1.0; BLOCK * 2],
            sample_rate: SR,
        });
        let (mut session, mut engine) = session(vec![Track::new(TrackSource::Instrument {
            instrument: Instrument::Sampler(sampler),
            clips: vec![MidiClip {
                start: 0,
                length: BLOCK as u64,
                notes: vec![Note {
                    start: 64,
                    end: 192,
                    note: 60,
                }],
            }],
        })]);
        session.toggle_play();

        let mut out = vec![0.0; BLOCK];
        engine.process_block(&mut out);

        assert!(out[..64].iter().all(|sample| *sample == 0.0));
        assert!(out[64..192].iter().all(|sample| *sample == 1.0));
        assert!(out[192..].iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn overlapping_notes_retrigger() {
        use crate::midi::Note;

        let sampler = Sampler::new(AudioBuffer {
            samples: vec![1.0; BLOCK * 8],
            sample_rate: SR,
        });
        let (mut session, mut engine) = session(vec![Track::new(TrackSource::Instrument {
            instrument: Instrument::Sampler(sampler),
            clips: vec![MidiClip {
                start: 0,
                length: 1024,
                notes: vec![
                    Note {
                        start: 0,
                        end: 512,
                        note: 60,
                    },
                    Note {
                        start: 256,
                        end: 768,
                        note: 60,
                    },
                ],
            }],
        })]);
        session.toggle_play();

        let mut out = vec![0.0; 1024];
        for block in out.chunks_mut(BLOCK) {
            engine.process_block(block);
        }

        assert!(out[..768].iter().all(|sample| *sample == 1.0));
        assert!(out[768..].iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn seeking_chases_notes() {
        use crate::midi::Note;

        let sampler = Sampler::new(AudioBuffer {
            samples: vec![1.0; BLOCK * 32],
            sample_rate: SR,
        });
        let (mut session, mut engine) = session(vec![Track::new(TrackSource::Instrument {
            instrument: Instrument::Sampler(sampler),
            clips: vec![MidiClip {
                start: 0,
                length: 4096,
                notes: vec![Note {
                    start: 0,
                    end: 4096,
                    note: 60,
                }],
            }],
        })]);
        let mut out = vec![0.0; BLOCK];

        session.set_playhead(1000);
        session.toggle_play();
        engine.process_block(&mut out);
        assert!(out.iter().all(|sample| *sample == 1.0), "play mid-note");

        session.set_playhead(10_000);
        engine.process_block(&mut out);
        assert!(out.iter().all(|sample| *sample == 0.0), "seek past note");

        session.set_playhead(2000);
        engine.process_block(&mut out);
        assert!(out.iter().all(|sample| *sample == 1.0), "seek into note");

        session.set_playhead(4096);
        engine.process_block(&mut out);
        assert!(out.iter().all(|sample| *sample == 0.0), "seek to note end");
    }

    #[test]
    fn seeking_into_overlapping_notes_plays_one_voice() {
        use crate::midi::Note;

        let note = |start| Note {
            start,
            end: 4096,
            note: 60,
        };
        let render = |start| {
            let sampler = Sampler::new(AudioBuffer {
                samples: vec![1.0; BLOCK * 32],
                sample_rate: SR,
            });
            let (mut session, mut engine) = session(vec![Track::new(TrackSource::Instrument {
                instrument: Instrument::Sampler(sampler),
                clips: vec![MidiClip {
                    start: 0,
                    length: 4096,
                    notes: vec![note(0), note(1024)],
                }],
            })]);
            session.set_playhead(start);
            session.toggle_play();
            let mut out = vec![0.0; 4096 - start as usize];
            for block in out.chunks_mut(BLOCK) {
                engine.process_block(block);
            }
            out
        };

        let from_start = render(0);
        assert!(from_start.iter().all(|sample| *sample == 1.0));
        assert_eq!(render(2048)[0], from_start[2048]);
    }

    #[test]
    fn seeking_into_overlapping_drummer_notes_keeps_the_latest() {
        use crate::midi::Note;

        let older = Note {
            start: 0,
            end: 192_000,
            note: 62,
        };
        let latest = Note {
            start: 30_000,
            end: 192_000,
            note: 60,
        };
        let render = |notes| {
            let (mut session, mut engine) = session(vec![Track::new(TrackSource::Instrument {
                instrument: Instrument::new(InstrumentKind::Drummer),
                clips: vec![MidiClip {
                    start: 0,
                    length: 192_000,
                    notes,
                }],
            })]);
            session.set_playhead(40_000);
            session.toggle_play();
            let mut out = vec![0.0; SR as usize];
            engine.process_block(&mut out);
            out
        };

        assert!(render(vec![older, latest]) == render(vec![latest]));
    }

    #[test]
    fn lpf_plugin_is_stable_at_24k() {
        use crate::plugin::{Plugin, PluginKind};
        use crate::project::{Id, PluginSlot};

        let sample_rate = 24_000.0;
        let mut plugin = Plugin::new(PluginKind::Lpf);
        let mut ui = plugin.new_ui();
        for _ in 0..5 {
            ui.handle_input(&mut plugin, Input::Turn { knob: 2, delta: 1 });
        }
        let mut track = Track::new(TrackSource::Audio {
            clips: vec![AudioClip::new(
                0,
                AudioBuffer {
                    samples: (0..24_000)
                        .map(|i| if i / 50 % 2 == 0 { 0.5 } else { -0.5 })
                        .collect(),
                    sample_rate,
                },
            )],
        });
        track.plugins.push(PluginSlot {
            id: Id::unique(),
            plugin,
        });
        let project = Project {
            bpm: 120.0,
            tracks: vec![track],
        };
        let (mut session, mut engine) = Session::new(project, sample_rate);
        session.toggle_play();

        let mut out = vec![0.0; 24_000];
        engine.process_block(&mut out);
        let peak = out.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
        assert!(peak < 10.0, "filter blew up: peak {peak}");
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

    const CLIP_FRAMES: u64 = 1024;

    #[derive(Debug)]
    enum Clips {
        Midi(Vec<MidiClip>),
        Audio(Vec<AudioClip>),
    }

    fn random_clips() -> impl Strategy<Value = Clips> {
        let note =
            (0..CLIP_FRAMES / 2, 1..CLIP_FRAMES / 2, 48..72u8).prop_map(|(start, length, note)| {
                midi::Note {
                    start,
                    end: start + length,
                    note,
                }
            });
        let midi =
            (0..CLIP_FRAMES, 1..CLIP_FRAMES, vec(note, 0..5)).prop_map(|(start, length, notes)| {
                MidiClip {
                    start,
                    length,
                    notes,
                }
            });
        let audio = (
            0..CLIP_FRAMES,
            1..CLIP_FRAMES as usize,
            select(&[SR, 44_100.0]),
        )
            .prop_map(|(start, length, sample_rate)| {
                AudioClip::new(
                    start,
                    AudioBuffer {
                        samples: vec![0.0; length],
                        sample_rate,
                    },
                )
            });
        prop_oneof![
            vec(midi, 1..5).prop_map(Clips::Midi),
            vec(audio, 1..5).prop_map(Clips::Audio),
        ]
    }

    fn session_with_clips(clips: Clips) -> (Session, Engine) {
        let source = match clips {
            Clips::Midi(clips) => TrackSource::Instrument {
                instrument: Instrument::new(InstrumentKind::Sampler),
                clips,
            },
            Clips::Audio(clips) => TrackSource::Audio { clips },
        };
        session(vec![Track::new(source)])
    }

    #[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
    enum Content {
        Note(u8),
        Audio {
            buffer: *const AudioBuffer,
            frame: midi::Frame,
        },
    }

    fn contents_at(source: &TrackSource, frame: midi::Frame) -> Vec<Content> {
        let mut contents = Vec::new();
        match source {
            TrackSource::Instrument { clips, .. } => {
                for clip in clips {
                    for note in &clip.notes {
                        let start = clip.start + note.start;
                        let end = clip.start + note.end.min(clip.length);
                        if (start..end).contains(&frame) {
                            contents.push(Content::Note(note.note));
                        }
                    }
                }
            }
            TrackSource::Audio { clips } => {
                for clip in clips {
                    if (clip.start..clip.end(SR)).contains(&frame) {
                        contents.push(Content::Audio {
                            buffer: std::sync::Arc::as_ptr(&clip.audio),
                            frame: clip.source_frame(frame),
                        });
                    }
                }
            }
        }
        contents.sort();
        contents
    }

    proptest! {
        #[test]
        fn cut_and_paste(clips in random_clips(), start in 0..2 * CLIP_FRAMES, length in 1..CLIP_FRAMES) {
            let (mut session, _engine) = session_with_clips(clips);
            let range = start..start + length;
            let before = session.track(0).source.clone();
            let (mut yank, _yank_engine) = Session::new(session.project.clone(), SR);
            yank.cut(range.clone(), false);

            session.cut(range.clone(), true);
            let cut = session.track(0).source.clone();
            session.paste(start);
            let pasted = &session.track(0).source;

            for frame in 0..3 * CLIP_FRAMES {
                let original = contents_at(&before, frame);
                if range.contains(&frame) {
                    assert!(contents_at(&cut, frame).is_empty(), "cut at {frame}");
                } else {
                    assert_eq!(contents_at(&cut, frame), original, "cut at {frame}");
                }
                assert_eq!(contents_at(pasted, frame), original, "paste at {frame}");
                assert_eq!(contents_at(&yank.track(0).source, frame), original, "yank at {frame}");
            }
        }

        #[test]
        fn random_keys_dont_crash(clips in random_clips(), inputs in {
            let key = select(&POLL_KEYS);
            let mods = select(&[Mods::None, Mods::Shift, Mods::Meta, Mods::ShiftMeta]);
            let input = prop_oneof![
                3 => (key.clone(), mods.clone()).prop_map(|(key, mods)| Input::Press { key, mods }),
                1 => (key, mods).prop_map(|(key, mods)| Input::Release { key, mods }),
                1 => (0..4usize, select(&[-1, 1])).prop_map(|(knob, delta)| Input::Turn { knob, delta }),
            ];
            vec(input, 1..=200)
        }) {
            let (session, mut engine) = session_with_clips(clips);
            let mut app = App::new(session, Icons::default());
            for input in inputs {
                app.handle_input(input);
                engine.process_block(&mut [0.0; 64]);
            }
        }
    }
}
