use raylib::prelude::*;

use crate::input::{Input, Key, Mods, POLL_KEYS};

pub const WIDTH: i32 = 128;
pub const HEIGHT: i32 = 128;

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
    }
}

pub fn poll_inputs(rl: &RaylibHandle) -> Vec<Input> {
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
            out.push(Input::Press { key: k, mods });
        }
    }
    for (key, knob, delta) in [
        (KEY_F1, 0, -1),
        (KEY_F2, 0, 1),
        (KEY_F3, 1, -1),
        (KEY_F4, 1, 1),
        (KEY_F5, 2, -1),
        (KEY_F6, 2, 1),
        (KEY_F7, 3, -1),
        (KEY_F8, 3, 1),
    ] {
        if rl.is_key_pressed(key) {
            out.push(Input::Turn { knob, delta });
        }
    }
    for &k in POLL_KEYS.iter() {
        if rl.is_key_released(rl_key(k)) {
            out.push(Input::Release { key: k, mods });
        }
    }
    out
}

#[cfg(not(feature = "hw"))]
pub struct Screen;

#[cfg(not(feature = "hw"))]
impl Screen {
    pub fn open() -> Self {
        Self
    }

    pub fn poll_inputs(&self, rl: &RaylibHandle) -> Vec<Input> {
        poll_inputs(rl)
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

pub fn draw_list<D: RaylibDraw>(
    d: &mut D,
    names: impl Iterator<Item = impl AsRef<str>>,
    selected: usize,
) {
    let rows = (HEIGHT / 16) as usize;
    let first = selected.saturating_sub(rows - 1);
    for (i, name) in names.enumerate().skip(first).take(rows) {
        let y = (i - first) as i32 * 16;
        let color = if i == selected {
            Color::RED
        } else {
            Color::BLUE
        };
        d.draw_rectangle(0, y, WIDTH, 16, Color::DARKGRAY);
        d.draw_text(name.as_ref(), 0, y, 5, color);
    }
}
