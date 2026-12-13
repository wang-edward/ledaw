use std::collections::HashMap;

use raylib::prelude::*;

use crate::audio::Sample;
use crate::input::{Input, Key, Mods};
use crate::instrument::{Instrument, InstrumentKind, InstrumentUi, LIST as INSTRUMENT_LIST};
use crate::interface::{self, HEIGHT, WIDTH, draw_text_centered};
use crate::midi::{self, frames_to_beats};
use crate::plugin::{LIST as PLUGIN_LIST, Plugin, PluginKind, PluginUi};
use crate::project::{Id, MAX_PLUGINS, MAX_TRACKS, PluginSlot, Track, TrackSource};
use crate::session::{Scope, Session};

pub enum Action {
    None,
    GoBack,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Normal,
    Insert,
}

enum Operator {
    Delete,
    Yank,
}

#[derive(Clone, Copy)]
struct BeatFrame {
    center: f32,
    radius: f32,
}
impl BeatFrame {
    fn left(&self) -> f32 {
        self.center - self.radius
    }
    fn right(&self) -> f32 {
        self.center + self.radius
    }
    fn width(&self) -> f32 {
        self.radius * 2.0
    }
}

#[derive(Default)]
pub struct Icons {
    map: HashMap<&'static str, Texture2D>,
}
impl Icons {
    /// Best-effort load; missing assets just render without an icon.
    pub fn load(rl: &mut RaylibHandle, thread: &RaylibThread) -> Self {
        let mut map = HashMap::new();
        if let Ok(t) = rl.load_texture(
            thread,
            concat!(env!("CARGO_MANIFEST_DIR"), "/assets/water_spell.png"),
        ) {
            map.insert("lpf", t);
        }
        if let Ok(t) = rl.load_texture(
            thread,
            concat!(env!("CARGO_MANIFEST_DIR"), "/assets/slowed.png"),
        ) {
            map.insert("delay", t);
        }
        Self { map }
    }
    fn get(&self, kind: PluginKind) -> Option<&Texture2D> {
        self.map.get(kind.name())
    }
}

pub struct App {
    session: Session,
    icons: Icons,

    mode: Mode,
    octave: i8,
    active_notes: HashMap<Key, u8>,
    timeline: TimelineUi,
}

enum TimelineScreen {
    Overview,
    MidiEditor,
    Track(TrackUi),
}

struct TimelineUi {
    screen: TimelineScreen,
    frame: BeatFrame,
    bar_width: f32,
    cursor: midi::Frame,
    pending: Option<Operator>,
    step_size: f32,
}

enum TrackScreen {
    Overview,
    Plugin(PluginUi),
    PluginSelector,
    InstrumentPicker(usize),
    Instrument(InstrumentUi),
}

struct TrackUi {
    screen: TrackScreen,
    active_plugin: usize,
    selector_index: usize,
}

const HEADER_HEIGHT: i32 = 12;
const ROW_HEIGHT: i32 = 28;

impl App {
    pub fn new(session: Session, icons: Icons) -> Self {
        Self {
            session,
            icons,
            mode: Mode::Normal,
            octave: 0,
            active_notes: HashMap::new(),
            timeline: TimelineUi::new(),
        }
    }

    pub fn session(&mut self) -> &mut Session {
        &mut self.session
    }

    pub fn handle_input(&mut self, input: Input) {
        let eng = &mut self.session;
        match self.mode {
            Mode::Insert => match input {
                Input::Press {
                    key: Key::LeftShift,
                    ..
                } => self.octave = (self.octave + 1).min(4),
                Input::Press {
                    key: Key::LeftSuper,
                    ..
                } => self.octave = (self.octave - 1).max(-4),
                Input::Press { key, .. } => match interface::key_to_midi(key) {
                    Some(note) => {
                        let note = note.saturating_add_signed(self.octave * 12);
                        self.active_notes.insert(key, note);
                        eng.note_on(note);
                    }
                    None if key == Key::Escape => {
                        for (_, note) in self.active_notes.drain() {
                            eng.note_off(note);
                        }
                        self.mode = Mode::Normal;
                    }
                    None => {}
                },
                Input::Release { key, .. } => {
                    if let Some(held) = self.active_notes.remove(&key) {
                        eng.note_off(held);
                    }
                }
                Input::Turn { .. } => self.timeline.handle_input(input, eng),
            },
            Mode::Normal => match input {
                Input::Press { key: Key::I, .. } => {
                    self.timeline.pending = None;
                    self.mode = Mode::Insert;
                }
                Input::Press { .. } | Input::Turn { .. } => {
                    self.timeline.handle_input(input, eng);
                }
                Input::Release { .. } => {}
            },
        }
        self.session.publish(
            self.timeline.scope(&self.session),
            match input {
                Input::Turn { knob, .. } => Some(knob),
                _ => None,
            },
        );
    }

    pub fn render<D: RaylibDraw>(&mut self, d: &mut D) {
        self.session.take_input();
        let eng = &self.session;
        self.timeline.render(d, eng, &self.icons);

        if self.mode == Mode::Insert {
            d.draw_rectangle_lines(0, 0, WIDTH, HEIGHT, Color::PURPLE);
        }
        if eng.recording {
            d.draw_rectangle_lines(1, 1, WIDTH - 2, HEIGHT - 2, Color::RED);
        }
        if matches!(self.timeline.screen, TimelineScreen::Overview)
            && !eng.playing
            && !eng.recording
        {
            let beat = frames_to_beats(self.timeline.cursor, eng.bpm(), eng.sample_rate());
            let frame = &self.timeline.frame;
            let x = ((beat - frame.left()) / frame.width() * WIDTH as f32) as i32;
            let y = HEADER_HEIGHT + eng.active_track as i32 * ROW_HEIGHT;
            let width = (self.timeline.step_size / frame.width() * WIDTH as f32) as i32;
            d.draw_rectangle_lines(x, y, width.max(1), ROW_HEIGHT, Color::RED);
        }
    }
}

impl TimelineUi {
    fn new() -> Self {
        Self {
            screen: TimelineScreen::Overview,
            frame: BeatFrame {
                center: 0.0,
                radius: 8.0,
            },
            bar_width: 4.0,
            cursor: 0,
            pending: None,
            step_size: 4.0,
        }
    }

    fn grid_step(&self, eng: &Session) -> midi::Frame {
        midi::beats_to_frames(self.step_size, eng.bpm(), eng.sample_rate()).max(1)
    }

    fn cursor_focus(&mut self, eng: &Session) {
        let beat = frames_to_beats(self.cursor, eng.bpm(), eng.sample_rate());
        if beat < self.frame.left() {
            self.frame.center = beat + self.frame.radius;
        } else if beat + self.step_size > self.frame.right() {
            self.frame.center = beat + self.step_size - self.frame.radius;
        }
    }

    fn seek_to_cursor(&mut self, eng: &mut Session) {
        eng.set_playhead(self.cursor);
        self.frame.center = frames_to_beats(self.cursor, eng.bpm(), eng.sample_rate());
    }

    fn cursor_to_playhead(&mut self, eng: &Session) {
        let bar = midi::beats_to_frames(self.bar_width, eng.bpm(), eng.sample_rate()).max(1);
        self.cursor = eng.playhead() / bar * bar;
        self.cursor_focus(eng);
    }

    fn scope(&self, eng: &Session) -> Scope {
        match &self.screen {
            TimelineScreen::Track(track_ui) => {
                let track = eng.track(eng.active_track);
                match track_ui.screen {
                    TrackScreen::Plugin(_) => {
                        Scope::Plugin(track.id, track.plugins[track_ui.active_plugin].id)
                    }
                    TrackScreen::Instrument(_) => Scope::Instrument(track.id),
                    _ => Scope::Track(track.id),
                }
            }
            TimelineScreen::MidiEditor => Scope::Track(eng.track(eng.active_track).id),
            TimelineScreen::Overview => Scope::Timeline,
        }
    }

    fn handle_input(&mut self, input: Input, eng: &mut Session) {
        let operator = match input {
            Input::Press { .. } => self.pending.take(),
            _ => None,
        };
        let scope = self.scope(eng);
        match (&mut self.screen, input) {
            (TimelineScreen::MidiEditor, Input::Press { key: Key::U, .. }) => {}
            (screen, Input::Press { key: Key::U, mods }) => {
                match mods {
                    Mods::None => eng.undo(scope),
                    Mods::Shift => eng.redo(scope),
                    _ => {}
                }
                if let TimelineScreen::Track(track_ui) = screen {
                    let plugins = eng.track(eng.active_track).plugins.len();
                    track_ui.active_plugin = track_ui.active_plugin.min(plugins.saturating_sub(1));
                }
            }
            (TimelineScreen::Overview, Input::Press { key, mods }) => match (key, mods) {
                (Key::D, Mods::None) if !eng.playing && operator.is_none() => {
                    self.pending = Some(Operator::Delete)
                }
                (Key::Y, Mods::None) if !eng.playing && operator.is_none() => {
                    self.pending = Some(Operator::Yank)
                }
                (Key::Y, Mods::None) if matches!(operator, Some(Operator::Yank)) => {
                    let first = match &eng.track(eng.active_track).source {
                        TrackSource::Instrument { clips, .. } => {
                            clips.iter().map(|c| c.start).min()
                        }
                        TrackSource::Audio { clips } => clips.iter().map(|c| c.start).min(),
                    };
                    if let Some(first) = first {
                        eng.cut(first..midi::Frame::MAX, false);
                    }
                }
                (Key::P, Mods::None) if !eng.playing => eng.paste(self.cursor),
                (Key::Enter, _) => self.screen = TimelineScreen::Track(TrackUi::new()),
                (Key::M, _) => self.screen = TimelineScreen::MidiEditor,
                (Key::W | Key::B | Key::E, _) if !eng.playing => {
                    let mut destination = None;
                    let mut track_end = 0;
                    let mut consider = |start: midi::Frame, end: midi::Frame| match key {
                        Key::B if start < self.cursor => {
                            destination = Some(start.max(destination.unwrap_or(start)))
                        }
                        Key::W if start > self.cursor => {
                            destination = Some(start.min(destination.unwrap_or(start)))
                        }
                        Key::E if end > self.cursor => {
                            destination = Some(end.min(destination.unwrap_or(end)))
                        }
                        Key::W => track_end = track_end.max(end),
                        _ => {}
                    };
                    if let Some(track) = eng.tracks().get(eng.active_track) {
                        match &track.source {
                            TrackSource::Instrument { clips, .. } => {
                                for clip in clips {
                                    consider(clip.start, clip.start + clip.length);
                                }
                            }
                            TrackSource::Audio { clips } => {
                                for clip in clips {
                                    consider(clip.start, clip.end(eng.sample_rate()));
                                }
                            }
                        }
                    }
                    if key == Key::W && destination.is_none() && self.cursor < track_end {
                        destination = Some(track_end);
                    }
                    if let Some(mut frame) = destination {
                        let range = self.cursor.min(frame)..self.cursor.max(frame);
                        match operator {
                            None => {}
                            Some(Operator::Delete) => {
                                eng.cut(range, true);
                                if key == Key::E {
                                    let step = self.grid_step(eng);
                                    frame = (frame - 1) / step * step;
                                }
                            }
                            Some(Operator::Yank) => {
                                eng.cut(range, false);
                                frame = self.cursor;
                            }
                        }
                        self.cursor = frame;
                        self.cursor_focus(eng);
                    }
                }
                (Key::H | Key::L, _) if !eng.playing => {
                    let step = self.grid_step(eng);
                    let frame = if key == Key::H {
                        self.cursor.saturating_sub(1) / step * step
                    } else {
                        (self.cursor / step + 1) * step
                    };
                    let range = self.cursor.min(frame)..self.cursor.max(frame) + step;
                    match operator {
                        None => self.cursor = frame,
                        Some(Operator::Delete) => {
                            eng.cut(range, true);
                            self.cursor = self.cursor.min(frame);
                        }
                        Some(Operator::Yank) => eng.cut(range, false),
                    }
                    self.cursor_focus(eng);
                }
                (Key::J, _) if !eng.recording => {
                    let at = eng.active_track;
                    if at + 1 < eng.track_count() {
                        eng.set_active_track(at + 1);
                    }
                }
                (Key::K, _) if !eng.recording => {
                    let at = eng.active_track;
                    if at > 0 {
                        eng.set_active_track(at - 1);
                    }
                }
                (Key::Space, _) => {
                    if eng.playing {
                        eng.toggle_play();
                        self.cursor_to_playhead(eng);
                    } else {
                        self.seek_to_cursor(eng);
                        eng.toggle_play();
                    }
                }
                (Key::X, _) if !eng.playing => {
                    eng.cut(self.cursor..self.cursor + self.grid_step(eng), true)
                }
                (Key::Backspace, _) if !eng.playing && !eng.recording => {
                    self.cursor = 0;
                    self.cursor_focus(eng);
                }
                (Key::R, _) => {
                    if eng.recording {
                        eng.toggle_record();
                        self.cursor_to_playhead(eng);
                    } else if eng.playing {
                        eng.toggle_record();
                    } else {
                        self.seek_to_cursor(eng);
                        eng.toggle_record();
                    }
                }
                (Key::O, Mods::None) => {
                    eng.add_track(Track::new(TrackSource::Instrument {
                        instrument: Instrument::new(InstrumentKind::Sampler),
                        clips: Vec::new(),
                    }));
                }
                (Key::O, Mods::Shift) => {
                    eng.add_track(Track::new(TrackSource::Audio { clips: Vec::new() }));
                }
                // TODO #138 remap for pcb
                (Key::Minus, _) => {
                    let at = eng.active_track;
                    eng.remove_track(at);
                }
                (Key::RightBracket, _) => self.frame.radius = (self.frame.radius / 2.0).max(2.0),
                (Key::LeftBracket, _) => self.frame.radius = (self.frame.radius * 2.0).min(128.0),
                _ => {}
            },
            (
                TimelineScreen::MidiEditor,
                Input::Press {
                    key: Key::Backspace,
                    ..
                },
            ) => {
                self.screen = TimelineScreen::Overview;
            }
            (TimelineScreen::Track(track_ui), _) => {
                let at = eng.active_track;
                if track_ui.handle_input(eng.track_mut(at), input) {
                    self.screen = TimelineScreen::Overview;
                }
            }
            _ => {}
        }
    }

    fn render<D: RaylibDraw>(&mut self, d: &mut D, eng: &Session, icons: &Icons) {
        match &self.screen {
            TimelineScreen::Overview => {
                d.draw_text("TIMELINE_OVERVIEW", 30, 30, 10, Color::LIGHTGRAY);
                match self.pending {
                    Some(Operator::Delete) => d.draw_text("d", 2, 1, 10, Color::RED),
                    Some(Operator::Yank) => d.draw_text("y", 2, 1, 10, Color::YELLOW),
                    None => {}
                }
                let w = WIDTH as f32;
                let num_rows = eng.track_count().min(MAX_TRACKS);
                let b = frames_to_beats(eng.playhead(), eng.bpm(), eng.sample_rate());

                if eng.playing {
                    self.frame.center = b;
                }

                let position = if eng.playing {
                    b
                } else {
                    frames_to_beats(self.cursor, eng.bpm(), eng.sample_rate())
                };
                let bar = (position / self.bar_width).floor() as i32;
                let beat_in_bar = (position % self.bar_width) as i32;
                let label = format!("{}.{}", bar + 1, beat_in_bar + 1);
                draw_text_centered(d, &label, WIDTH / 2, HEADER_HEIGHT / 2, 8, Color::WHITE);

                let mut bar_pos = (self.frame.left() / self.bar_width).floor() * self.bar_width;
                while bar_pos < self.frame.right() {
                    let pct = (bar_pos - self.frame.left()) / self.frame.width();
                    let x = (pct * w) as i32;
                    d.draw_line(
                        x,
                        HEADER_HEIGHT,
                        x,
                        HEADER_HEIGHT + num_rows as i32 * ROW_HEIGHT,
                        Color::DARKGRAY,
                    );
                    bar_pos += self.bar_width;
                }

                let frame_at = |x: i32| {
                    let beat = self.frame.left() + x as f32 / w * self.frame.width();
                    midi::beats_to_frames(beat, eng.bpm(), eng.sample_rate())
                };
                let visible_span = |start, end| {
                    let beat = |frame| frames_to_beats(frame, eng.bpm(), eng.sample_rate());
                    let (left, right) = (beat(start), beat(end));
                    if right < self.frame.left() || left > self.frame.right() {
                        return None;
                    }
                    let x = |beat| ((beat - self.frame.left()) / self.frame.width() * w) as i32;
                    let x1 = x(left).max(0);
                    Some((x1, x(right).min(WIDTH).max(x1 + 1)))
                };

                for i in 0..num_rows {
                    let row_y = i as i32 * ROW_HEIGHT + HEADER_HEIGHT;
                    d.draw_rectangle_lines(0, row_y, WIDTH, ROW_HEIGHT, Color::DARKGRAY);

                    let mut low = u8::MAX as i32;
                    let mut high = 0;
                    let mut include = |pitch: u8| {
                        low = low.min(pitch as i32);
                        high = high.max(pitch as i32);
                    };
                    if let TrackSource::Instrument { clips, .. } = &eng.track(i).source {
                        for clip in clips {
                            for note in clip.notes.iter().filter(|n| n.start < clip.length) {
                                include(note.note);
                            }
                        }
                    }
                    if eng.is_recording_track(i) {
                        for note in eng.recording_preview_notes() {
                            include(note.note);
                        }
                    }
                    let steps = ROW_HEIGHT - 5;
                    let top = high.max(low + steps);
                    let note_y = |pitch: u8| row_y + 2 + (top - pitch as i32) * steps / (top - low);

                    match &eng.track(i).source {
                        TrackSource::Instrument { clips, .. } => {
                            for clip in clips {
                                let Some((x1, x2)) =
                                    visible_span(clip.start, clip.start + clip.length)
                                else {
                                    continue;
                                };
                                d.draw_rectangle(
                                    x1,
                                    row_y + 1,
                                    x2 - x1,
                                    ROW_HEIGHT - 2,
                                    Color::new(0, 96, 48, 80),
                                );
                                d.draw_rectangle_lines(
                                    x1,
                                    row_y + 1,
                                    x2 - x1,
                                    ROW_HEIGHT - 2,
                                    Color::DARKGREEN,
                                );
                                for note in &clip.notes {
                                    if note.start >= clip.length {
                                        continue;
                                    }
                                    let Some((x1, x2)) = visible_span(
                                        clip.start + note.start,
                                        clip.start + note.end.min(clip.length),
                                    ) else {
                                        continue;
                                    };
                                    let ny = note_y(note.note);
                                    d.draw_line(x1, ny, x2, ny, Color::GREEN);
                                }
                            }
                        }
                        TrackSource::Audio { clips } => {
                            for clip in clips {
                                if clip.audio.samples.is_empty() || clip.audio.sample_rate <= 0.0 {
                                    continue;
                                }

                                let Some((x1, x2)) =
                                    visible_span(clip.start, clip.end(eng.sample_rate()))
                                else {
                                    continue;
                                };

                                d.draw_rectangle(
                                    x1,
                                    row_y + 1,
                                    x2 - x1,
                                    ROW_HEIGHT - 1,
                                    Color::new(0, 82, 172, 128),
                                );

                                let ratio = clip.audio.sample_rate / eng.sample_rate();
                                let last =
                                    clip.sample_index(clip.end(eng.sample_rate()) - 1, ratio);
                                let samples =
                                    &clip.audio.samples[..(last + 1).min(clip.audio.samples.len())];
                                draw_waveform(d, x1..x2, row_y, samples, |x| {
                                    clip.sample_index(frame_at(x), ratio)
                                });
                            }
                        }
                    }

                    if eng.is_recording_track(i)
                        && let TrackSource::Audio { .. } = eng.track(i).source
                    {
                        let (start, samples, sample_rate) = eng.recording_preview_audio();
                        let ratio = sample_rate / eng.sample_rate();
                        let end = start + (samples.len() as f32 / ratio) as midi::Frame;
                        if !samples.is_empty()
                            && let Some((x1, x2)) = visible_span(start, end)
                        {
                            d.draw_rectangle(
                                x1,
                                row_y + 1,
                                x2 - x1,
                                ROW_HEIGHT - 2,
                                Color::new(172, 0, 0, 80),
                            );
                            draw_waveform(d, x1..x2, row_y, samples, |x| {
                                (frame_at(x).saturating_sub(start) as f32 * ratio) as usize
                            });
                        }
                    }

                    if eng.is_recording_track(i) {
                        for note in eng.recording_preview_notes() {
                            let Some((x1, x2)) = visible_span(note.start, note.end) else {
                                continue;
                            };
                            let ny = note_y(note.note);
                            d.draw_line(x1, ny, x2, ny, Color::RED);
                        }
                    }
                }

                if self.frame.left() < b && b < self.frame.right() {
                    let pct = (b - self.frame.left()) / self.frame.width();
                    let x = (pct * w) as i32;
                    d.draw_line(x, HEADER_HEIGHT, x, HEIGHT, Color::WHITE);
                }
            }
            TimelineScreen::MidiEditor => {
                d.draw_text("MIDI_EDITOR", 30, 30, 10, Color::LIGHTGRAY);
            }
            TimelineScreen::Track(track_ui) => {
                let at = eng.active_track;
                track_ui.render(eng.track(at), d, icons, at);
            }
        }
    }
}

impl TrackUi {
    fn new() -> Self {
        Self {
            screen: TrackScreen::Overview,
            active_plugin: 0,
            selector_index: 0,
        }
    }

    fn handle_input(&mut self, track: &mut Track, input: Input) -> bool {
        match (&mut self.screen, input) {
            (TrackScreen::Overview, Input::Press { key, .. }) => {
                let plugin_count = track.plugins.len();
                match key {
                    Key::Backspace => return true,
                    Key::A => self.screen = TrackScreen::PluginSelector,
                    Key::R if matches!(track.source, TrackSource::Instrument { .. }) => {
                        self.screen = TrackScreen::InstrumentPicker(0);
                    }
                    Key::S => {
                        if let TrackSource::Instrument { instrument, .. } = &track.source {
                            self.screen = TrackScreen::Instrument(instrument.new_ui());
                        }
                    }
                    Key::Enter => {
                        if let Some(slot) = track.plugins.get(self.active_plugin) {
                            self.screen = TrackScreen::Plugin(slot.plugin.new_ui());
                        }
                    }
                    Key::H if self.active_plugin > 0 => self.active_plugin -= 1,
                    Key::L if plugin_count > 0 => {
                        self.active_plugin = (self.active_plugin + 1).min(plugin_count - 1);
                    }
                    _ => {}
                }
            }
            (TrackScreen::Plugin(ui), _) => {
                if let Some(slot) = track.plugins.get_mut(self.active_plugin)
                    && let Action::GoBack = ui.handle_input(&mut slot.plugin, input)
                {
                    self.screen = TrackScreen::Overview;
                }
            }
            (TrackScreen::PluginSelector, Input::Press { key, .. }) => match key {
                Key::Backspace => self.screen = TrackScreen::Overview,
                Key::K if self.selector_index > 0 => self.selector_index -= 1,
                Key::J if self.selector_index + 1 < PLUGIN_LIST.len() => {
                    self.selector_index += 1;
                }
                Key::Enter if track.plugins.len() < MAX_PLUGINS => {
                    track.plugins.push(PluginSlot {
                        id: Id::unique(),
                        plugin: Plugin::new(PLUGIN_LIST[self.selector_index]),
                    });
                    self.screen = TrackScreen::Overview;
                }
                _ => {}
            },
            (TrackScreen::InstrumentPicker(index), Input::Press { key, .. }) => match key {
                Key::Backspace => self.screen = TrackScreen::Overview,
                Key::K if *index > 0 => *index -= 1,
                Key::J if *index + 1 < INSTRUMENT_LIST.len() => *index += 1,
                Key::Enter => {
                    if let TrackSource::Instrument { instrument, .. } = &mut track.source
                        && instrument.kind() != INSTRUMENT_LIST[*index]
                    {
                        *instrument = Instrument::new(INSTRUMENT_LIST[*index]);
                    }
                    self.screen = TrackScreen::Overview;
                }
                _ => {}
            },
            (TrackScreen::Instrument(ui), _) => match &mut track.source {
                TrackSource::Instrument { instrument, .. } => {
                    if let Action::GoBack = ui.handle_input(instrument, input) {
                        self.screen = TrackScreen::Overview;
                    }
                }
                TrackSource::Audio { .. } => self.screen = TrackScreen::Overview,
            },
            _ => {}
        }
        false
    }

    fn render<D: RaylibDraw>(&self, track: &Track, d: &mut D, icons: &Icons, track_idx: usize) {
        match &self.screen {
            TrackScreen::Overview => {
                d.draw_rectangle(0, 0, 32, 32, Color::RED);
                draw_text_centered(d, &track_idx.to_string(), 16, 16, 8, Color::LIGHTGRAY);

                for i in 0..5 {
                    d.draw_line(i * 32, 64, i * 32, 128, Color::WHITE);
                }
                for i in 0..3 {
                    d.draw_line(0, 64 + i * 32, 128, 64 + i * 32, Color::WHITE);
                }

                for (i, slot) in track.plugins.iter().enumerate() {
                    let x = (i as i32 % 4) * 32 + 16;
                    let y = (i as i32 / 4) * 32 + 64 + 16;
                    let kind = slot.plugin.kind();
                    if let Some(tex) = icons.get(kind) {
                        d.draw_texture(tex, x - 8, y - 8, Color::WHITE);
                    }
                    let name = kind.name();
                    let tw = crate::interface::measure_text(name, 10);
                    d.draw_text(name, x - tw / 2, y + 6, 10, Color::WHITE);
                    if i == self.active_plugin {
                        d.draw_circle(x, y, 5.0, Color::GREEN);
                    }
                }
                for i in track.plugins.len()..MAX_PLUGINS {
                    let x = (i as i32 % 4) * 32 + 16;
                    let y = (i as i32 / 4) * 32 + 64 + 16;
                    d.draw_circle(x, y, 1.0, Color::RED);
                    d.draw_text("none", x - 11, y + 4, 10, Color::WHITE);
                }

                d.draw_text("TRACK", 30, 30, 10, Color::LIGHTGRAY);
            }
            TrackScreen::Plugin(ui) => {
                if let Some(slot) = track.plugins.get(self.active_plugin) {
                    ui.render(&slot.plugin, d);
                }
            }
            TrackScreen::PluginSelector => {
                draw_list(
                    d,
                    PLUGIN_LIST.iter().map(|kind| kind.name()),
                    self.selector_index,
                );
            }
            TrackScreen::InstrumentPicker(index) => {
                draw_list(d, INSTRUMENT_LIST.iter().map(|kind| kind.name()), *index);
            }
            TrackScreen::Instrument(ui) => {
                if let TrackSource::Instrument { instrument, .. } = &track.source {
                    ui.render(instrument, d);
                }
            }
        }
    }
}

fn draw_list<D: RaylibDraw>(d: &mut D, names: impl Iterator<Item = &'static str>, selected: usize) {
    for (i, name) in names.enumerate() {
        let y = i as i32 * 16;
        let color = if i == selected {
            Color::RED
        } else {
            Color::BLUE
        };
        d.draw_rectangle(0, y, 128, 16, Color::DARKGRAY);
        d.draw_text(name, 0, y, 5, color);
    }
}

const WAVEFORM_DB_RANGE: f32 = 60.0;

fn draw_waveform<D: RaylibDraw>(
    d: &mut D,
    xs: std::ops::Range<i32>,
    row_y: i32,
    samples: &[Sample],
    sample_index_at: impl Fn(i32) -> usize,
) {
    debug_assert!(!samples.is_empty());
    let center = row_y + ROW_HEIGHT / 2;
    let amplitude = (ROW_HEIGHT / 2 - 3) as f32;
    for x in xs {
        let start_idx = sample_index_at(x).min(samples.len() - 1);
        let end_idx = sample_index_at(x + 1).clamp(start_idx + 1, samples.len());
        let peak = samples[start_idx..end_idx]
            .iter()
            .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
        let height = match peak > 0.0 {
            true => {
                let db = 20.0 * peak.log10();
                let level = ((db + WAVEFORM_DB_RANGE) / WAVEFORM_DB_RANGE).clamp(0.0, 1.0);
                ((level * amplitude) as i32).max(1)
            }
            false => 0,
        };
        d.draw_line(x, center - height, x, center + height, Color::WHITE);
    }
}
