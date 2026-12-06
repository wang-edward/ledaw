use raylib::prelude::*;

use crate::input::{Event, EventType, Input, Key, Mods, POLL_KEYS};

pub const WIDTH: i32 = 128;
pub const HEIGHT: i32 = 128;

/// Map our raylib-free `Key` onto raylib's `KeyboardKey` for polling.
pub fn rl_key(k: Key) -> KeyboardKey {
    use Key::*;
    use raylib::consts::KeyboardKey::*;
    match k {
        A => KEY_A,
        B => KEY_B,
        C => KEY_C,
        D => KEY_D,
        E => KEY_E,
        F => KEY_F,
        G => KEY_G,
        H => KEY_H,
        I => KEY_I,
        J => KEY_J,
        K => KEY_K,
        L => KEY_L,
        M => KEY_M,
        N => KEY_N,
        O => KEY_O,
        P => KEY_P,
        Q => KEY_Q,
        R => KEY_R,
        S => KEY_S,
        T => KEY_T,
        U => KEY_U,
        V => KEY_V,
        W => KEY_W,
        X => KEY_X,
        Y => KEY_Y,
        Z => KEY_Z,
        Zero => KEY_ZERO,
        One => KEY_ONE,
        Two => KEY_TWO,
        Three => KEY_THREE,
        Four => KEY_FOUR,
        Five => KEY_FIVE,
        Six => KEY_SIX,
        Seven => KEY_SEVEN,
        Eight => KEY_EIGHT,
        Nine => KEY_NINE,
        Escape => KEY_ESCAPE,
        Grave => KEY_GRAVE,
        Minus => KEY_MINUS,
        Equal => KEY_EQUAL,
        Backspace => KEY_BACKSPACE,
        Tab => KEY_TAB,
        CapsLock => KEY_CAPS_LOCK,
        LeftShift => KEY_LEFT_SHIFT,
        RightShift => KEY_RIGHT_SHIFT,
        LeftControl => KEY_LEFT_CONTROL,
        RightControl => KEY_RIGHT_CONTROL,
        LeftAlt => KEY_LEFT_ALT,
        RightAlt => KEY_RIGHT_ALT,
        LeftSuper => KEY_LEFT_SUPER,
        RightSuper => KEY_RIGHT_SUPER,
        LeftBracket => KEY_LEFT_BRACKET,
        RightBracket => KEY_RIGHT_BRACKET,
        Backslash => KEY_BACKSLASH,
        Semicolon => KEY_SEMICOLON,
        Apostrophe => KEY_APOSTROPHE,
        Enter => KEY_ENTER,
        Comma => KEY_COMMA,
        Period => KEY_PERIOD,
        Slash => KEY_SLASH,
        Space => KEY_SPACE,
        Up => KEY_UP,
        Down => KEY_DOWN,
        Left => KEY_LEFT,
        Right => KEY_RIGHT,
        Delete => KEY_DELETE,
        F1 => KEY_F1,
        F2 => KEY_F2,
        F3 => KEY_F3,
        F4 => KEY_F4,
        F5 => KEY_F5,
        F6 => KEY_F6,
        F7 => KEY_F7,
        F8 => KEY_F8,
        F9 => KEY_F9,
        F10 => KEY_F10,
        F11 => KEY_F11,
        F12 => KEY_F12,
    }
}

/// Collect this frame's key presses then releases (mirrors `interface.nextEvent`'s order).
pub fn poll_events(rl: &RaylibHandle) -> Vec<Input> {
    use raylib::consts::KeyboardKey::*;
    let mut out = Vec::new();
    let mods = match (
        rl.is_key_down(KEY_LEFT_SHIFT),
        rl.is_key_down(KEY_LEFT_SUPER),
    ) {
        (false, false) => Mods::None,
        (true, false) => Mods::Shift,
        (false, true) => Mods::Meta,
        (true, true) => Mods::ShiftMeta,
    };
    for &k in POLL_KEYS.iter() {
        if rl.is_key_pressed(rl_key(k)) {
            out.push(match turn(k) {
                Some((knob, delta)) => Input::Turn { knob, delta },
                None => Input::Key(Event {
                    ty: EventType::KeyPress,
                    key: k,
                    mods,
                }),
            });
        }
    }
    for &k in POLL_KEYS.iter() {
        if rl.is_key_released(rl_key(k)) && turn(k).is_none() {
            out.push(Input::Key(Event {
                ty: EventType::KeyRelease,
                key: k,
                mods,
            }));
        }
    }
    out
}

fn turn(key: Key) -> Option<(usize, i16)> {
    use Key::*;
    match key {
        F1 => Some((0, -1)),
        F2 => Some((0, 1)),
        F3 => Some((1, -1)),
        F4 => Some((1, 1)),
        F5 => Some((2, -1)),
        F6 => Some((2, 1)),
        F7 => Some((3, -1)),
        F8 => Some((3, 1)),
        _ => None,
    }
}

#[cfg(not(feature = "hw"))]
pub struct Screen;

#[cfg(not(feature = "hw"))]
impl Screen {
    pub fn open() -> Self {
        Self
    }

    pub fn poll_events(&self, rl: &RaylibHandle) -> Vec<Input> {
        poll_events(rl)
    }

    pub fn present(&mut self, _target: &RenderTexture2D) {}

    pub fn should_close(&self, rl: &RaylibHandle) -> bool {
        rl.window_should_close()
    }
}

#[cfg(not(feature = "hw"))]
pub fn key_to_midi(key: Key) -> Option<u8> {
    use Key::*;
    Some(match key {
        // white keys
        A => 48,          // C3
        S => 50,          // D3
        D => 52,          // E3
        F => 53,          // F3
        G => 55,          // G3
        H => 57,          // A3
        J => 59,          // B3
        K => 60,          // C4
        L => 62,          // D4
        Semicolon => 64,  // E4
        Apostrophe => 65, // F4
        // black keys
        W => 49, // C#3
        E => 51, // D#3
        T => 54, // F#3
        Y => 56, // G#3
        U => 58, // A#3
        O => 61, // C#4
        P => 63, // D#4
        _ => return None,
    })
}

#[cfg(feature = "hw")]
pub use crate::hw::{Screen, key_to_midi};

pub fn measure_text(text: &str, font_size: i32) -> i32 {
    let c = std::ffi::CString::new(text).unwrap_or_default();
    unsafe { raylib::ffi::MeasureText(c.as_ptr(), font_size) }
}

pub fn draw_text_centered<D: RaylibDraw>(
    d: &mut D,
    text: &str,
    cx: i32,
    cy: i32,
    size: i32,
    color: Color,
) {
    let w = measure_text(text, size);
    d.draw_text(text, cx - w / 2, cy - size / 2, size, color);
}
