//! ASCII → keycode tables used by the `type` and `stdin` subcommands.
//!
//! The original C version indexed `static const int32_t map[128]` with a
//! signed `char`, which read out of bounds for any byte >= 0x80 (every
//! continuation byte of a UTF-8 multibyte sequence). The Rust version uses
//! `u8` and returns `None` for any byte outside the printable ASCII range
//! we can actually emit on a US layout.

use crate::keycodes::*;

/// Apply the left-shift modifier when emitting this key.
pub const FLAG_SHIFT: u32 = 0x8000_0000;
/// Apply the left-ctrl modifier when emitting this key.
pub const FLAG_CTRL: u32 = 0x4000_0000;

/// Decoded keystroke: a raw keycode plus optional modifier flags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyDef {
    pub code: u16,
    pub shift: bool,
    pub ctrl: bool,
}

impl KeyDef {
    const fn plain(code: u16) -> Self {
        Self {
            code,
            shift: false,
            ctrl: false,
        }
    }
    const fn shifted(code: u16) -> Self {
        Self {
            code,
            shift: true,
            ctrl: false,
        }
    }
    const fn ctrl(code: u16) -> Self {
        Self {
            code,
            shift: false,
            ctrl: true,
        }
    }
}

/// Map a printable ASCII byte to its keycode + modifier state on a US
/// layout. Returns `None` for control bytes or any byte >= 0x80.
///
/// This is the safe replacement for `ascii2keycode_map[(int)c]` in
/// `Client/tool_type.c`.
pub fn map_ascii(b: u8) -> Option<KeyDef> {
    Some(match b {
        // 0x09 TAB, 0x0a LF
        0x09 => KeyDef::plain(KEY_TAB),
        0x0a => KeyDef::plain(KEY_ENTER),

        // 0x20..0x2f
        b' ' => KeyDef::plain(KEY_SPACE),
        b'!' => KeyDef::shifted(KEY_1),
        b'"' => KeyDef::shifted(KEY_APOSTROPHE),
        b'#' => KeyDef::shifted(KEY_3),
        b'$' => KeyDef::shifted(KEY_4),
        b'%' => KeyDef::shifted(KEY_5),
        b'&' => KeyDef::shifted(KEY_7),
        b'\'' => KeyDef::plain(KEY_APOSTROPHE),
        b'(' => KeyDef::shifted(KEY_9),
        b')' => KeyDef::shifted(KEY_0),
        b'*' => KeyDef::shifted(KEY_8),
        b'+' => KeyDef::shifted(KEY_EQUAL),
        b',' => KeyDef::plain(KEY_COMMA),
        b'-' => KeyDef::plain(KEY_MINUS),
        b'.' => KeyDef::plain(KEY_DOT),
        b'/' => KeyDef::plain(KEY_SLASH),

        // 0x30..0x39 digits
        b'0' => KeyDef::plain(KEY_0),
        b'1' => KeyDef::plain(KEY_1),
        b'2' => KeyDef::plain(KEY_2),
        b'3' => KeyDef::plain(KEY_3),
        b'4' => KeyDef::plain(KEY_4),
        b'5' => KeyDef::plain(KEY_5),
        b'6' => KeyDef::plain(KEY_6),
        b'7' => KeyDef::plain(KEY_7),
        b'8' => KeyDef::plain(KEY_8),
        b'9' => KeyDef::plain(KEY_9),

        // 0x3a..0x40
        b':' => KeyDef::shifted(KEY_SEMICOLON),
        b';' => KeyDef::plain(KEY_SEMICOLON),
        b'<' => KeyDef::shifted(KEY_COMMA),
        b'=' => KeyDef::plain(KEY_EQUAL),
        b'>' => KeyDef::shifted(KEY_DOT),
        b'?' => KeyDef::shifted(KEY_SLASH),
        b'@' => KeyDef::shifted(KEY_2),

        // 0x41..0x5a uppercase A..Z
        b'A'..=b'Z' => KeyDef::shifted(letter_keycode(b - b'A')),

        // 0x5b..0x60
        b'[' => KeyDef::plain(KEY_LEFTBRACE),
        b'\\' => KeyDef::plain(KEY_BACKSLASH),
        b']' => KeyDef::plain(KEY_RIGHTBRACE),
        b'^' => KeyDef::shifted(KEY_6),
        b'_' => KeyDef::shifted(KEY_MINUS),
        b'`' => KeyDef::plain(KEY_GRAVE),

        // 0x61..0x7a lowercase a..z
        b'a'..=b'z' => KeyDef::plain(letter_keycode(b - b'a')),

        // 0x7b..0x7e
        b'{' => KeyDef::shifted(KEY_LEFTBRACE),
        b'|' => KeyDef::shifted(KEY_BACKSLASH),
        b'}' => KeyDef::shifted(KEY_RIGHTBRACE),
        b'~' => KeyDef::shifted(KEY_GRAVE),

        _ => return None,
    })
}

/// Subset of `map_ascii` used by `stdin`: in addition to printable ASCII
/// we accept the C0 control range as Ctrl+letter combinations.
pub fn map_stdin_byte(b: u8) -> Option<KeyDef> {
    if let Some(kd) = map_ascii(b) {
        return Some(kd);
    }
    Some(match b {
        0x01..=0x07 => KeyDef::ctrl(letter_keycode(b - 0x01)), // ^A..^G
        0x08 => KeyDef::plain(KEY_BACKSPACE),                  // ^H == BS
        0x0b..=0x1a => KeyDef::ctrl(letter_keycode(b - 0x01)), // ^K..^Z
        0x1b => KeyDef::plain(KEY_ESC),
        0x7f => KeyDef::plain(KEY_BACKSPACE),
        _ => return None,
    })
}

/// CSI escape decoding for `stdin`: maps the byte after `\x1b[` to a key.
/// Same coverage as the original C: A..D arrows, plus PageUp / PageDown.
pub fn map_csi_byte(b: u8) -> Option<KeyDef> {
    Some(match b {
        b'A' => KeyDef::plain(KEY_UP),
        b'B' => KeyDef::plain(KEY_DOWN),
        b'C' => KeyDef::plain(KEY_RIGHT),
        b'D' => KeyDef::plain(KEY_LEFT),
        // The C code's table indexed by (byte - 'A'); 'K'/'L' map to PG-Up/Down.
        b'K' => KeyDef::plain(KEY_PAGEUP),
        b'L' => KeyDef::plain(KEY_PAGEDOWN),
        _ => return None,
    })
}

const fn letter_keycode(off: u8) -> u16 {
    // a/A..z/Z mapped to their KEY_* values. The Linux header lays them out
    // in QWERTY order, not alphabetical, so we use a const lookup.
    const ALPHA: [u16; 26] = [
        KEY_A, KEY_B, KEY_C, KEY_D, KEY_E, KEY_F, KEY_G, KEY_H, KEY_I, KEY_J, KEY_K, KEY_L, KEY_M,
        KEY_N, KEY_O, KEY_P, KEY_Q, KEY_R, KEY_S, KEY_T, KEY_U, KEY_V, KEY_W, KEY_X, KEY_Y, KEY_Z,
    ];
    ALPHA[off as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_ascii_returns_none_not_oob() {
        // Every continuation byte of UTF-8 is >= 0x80. The C version
        // crashed reading the static map; the Rust version returns None.
        for b in 0x80u8..=0xff {
            assert!(map_ascii(b).is_none(), "byte 0x{b:02x}");
        }
    }

    #[test]
    fn shift_letters() {
        let kd = map_ascii(b'A').unwrap();
        assert_eq!(kd.code, KEY_A);
        assert!(kd.shift);
        assert!(!kd.ctrl);
    }

    #[test]
    fn ctrl_letters_in_stdin_mode() {
        let kd = map_stdin_byte(0x03).unwrap(); // ^C
        assert_eq!(kd.code, KEY_C);
        assert!(kd.ctrl);
    }
}
