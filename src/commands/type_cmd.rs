//! `type` — type strings as if a user pressed each key.
//!
//! Renamed `type_cmd` because `type` is a reserved keyword in Rust.

use std::fs::File;
use std::io::{self, Read};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use clap::Args;

use crate::backend::Backend;
use crate::keycodes::KEY_LEFTSHIFT;
use crate::keymap::{map_ascii, KeyDef};
use crate::{Error, Result};

#[derive(Args, Debug)]
pub struct TypeArgs {
    /// Delay between each key event in ms. Default 20.
    #[arg(short = 'd', long = "key-delay", default_value_t = 20)]
    pub key_delay_ms: u32,

    /// Hold each key for this many ms between down and up. Default 20.
    #[arg(short = 'H', long = "key-hold", default_value_t = 20)]
    pub key_hold_ms: u32,

    /// Delay between successive positional strings, in ms. Default 0.
    #[arg(short = 'D', long = "next-delay", default_value_t = 0)]
    pub next_delay_ms: u32,

    /// Read the text to type from a file (or `-` for stdin).
    #[arg(short = 'f', long = "file")]
    pub file: Option<PathBuf>,

    /// Process backslash escapes (`\n`, `\t`, `\\`, `\xHH`). Defaults to on
    /// for positional args, off when reading from a file.
    #[arg(short = 'e', long = "escape")]
    pub escape: Option<bool>,

    /// Strings to type. Ignored when `--file` is set.
    pub strings: Vec<String>,
}

pub fn run(b: &mut dyn Backend, args: TypeArgs) -> Result<()> {
    let key_delay = Duration::from_millis(u64::from(args.key_delay_ms));
    let key_hold = Duration::from_millis(u64::from(args.key_hold_ms));
    let next_delay = Duration::from_millis(u64::from(args.next_delay_ms));

    if let Some(path) = args.file.as_ref() {
        let escape = args.escape.unwrap_or(false);
        let mut esc = EscapeState::new();
        let mut buf = [0u8; 4096];

        let mut reader: Box<dyn Read> = if path.as_os_str() == "-" {
            Box::new(io::stdin().lock())
        } else {
            Box::new(File::open(path)?)
        };

        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            for &byte in &buf[..n] {
                if let Some(out) = if escape { esc.feed(byte) } else { Some(byte) } {
                    type_byte(b, out, key_hold, key_delay)?;
                }
            }
        }
    } else {
        let escape = args.escape.unwrap_or(true);
        if args.strings.is_empty() {
            return Err(Error::InvalidArgument(
                "type: nothing to type (pass a string or --file)".into(),
            ));
        }

        let last_idx = args.strings.len() - 1;
        for (i, s) in args.strings.iter().enumerate() {
            let mut esc = EscapeState::new();
            for &byte in s.as_bytes() {
                if let Some(out) = if escape { esc.feed(byte) } else { Some(byte) } {
                    type_byte(b, out, key_hold, key_delay)?;
                }
            }
            if i != last_idx {
                thread::sleep(next_delay);
            }
        }
    }

    Ok(())
}

fn type_byte(b: &mut dyn Backend, byte: u8, hold: Duration, delay: Duration) -> Result<()> {
    let Some(kd) = map_ascii(byte) else {
        // Silently drop unrepresentable bytes (control chars, UTF-8
        // continuation bytes, etc.) — same effective behaviour as the C
        // version's `if (kdef == -1) return;`, just without the OOB read.
        return Ok(());
    };
    emit_keystroke(b, kd, hold)?;
    thread::sleep(delay);
    Ok(())
}

pub(crate) fn emit_keystroke(b: &mut dyn Backend, kd: KeyDef, hold: Duration) -> Result<()> {
    if kd.shift {
        b.emit_key(KEY_LEFTSHIFT, 1)?;
        b.sync()?;
    }
    b.emit_key(kd.code, 1)?;
    b.sync()?;
    thread::sleep(hold);
    b.emit_key(kd.code, 0)?;
    b.sync()?;
    if kd.shift {
        b.emit_key(KEY_LEFTSHIFT, 0)?;
        b.sync()?;
    }
    Ok(())
}

/// Streaming `\n` / `\t` / `\\` / `\xHH` decoder. Equivalent to the
/// state machine in the C version's `tool_type.c::escape()`, but with the
/// state owned by the caller instead of static storage.
#[derive(Default)]
struct EscapeState {
    stage: EscapeStage,
    hex_high: u8,
}

#[derive(Default, PartialEq, Eq)]
enum EscapeStage {
    #[default]
    Normal,
    AfterBackslash,
    AfterXHigh,
    AfterXLow,
}

impl EscapeState {
    fn new() -> Self {
        Self::default()
    }

    fn feed(&mut self, b: u8) -> Option<u8> {
        match self.stage {
            EscapeStage::Normal => {
                if b == b'\\' {
                    self.stage = EscapeStage::AfterBackslash;
                    None
                } else {
                    Some(b)
                }
            }
            EscapeStage::AfterBackslash => {
                self.stage = EscapeStage::Normal;
                match b {
                    b'n' => Some(b'\n'),
                    b't' => Some(b'\t'),
                    b'\\' => Some(b'\\'),
                    b'x' => {
                        self.stage = EscapeStage::AfterXHigh;
                        None
                    }
                    _ => None,
                }
            }
            EscapeStage::AfterXHigh => {
                self.hex_high = b;
                self.stage = EscapeStage::AfterXLow;
                None
            }
            EscapeStage::AfterXLow => {
                self.stage = EscapeStage::Normal;
                let hex = [self.hex_high, b];
                let s = std::str::from_utf8(&hex).ok()?;
                u8::from_str_radix(s, 16).ok()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_newline_and_tab() {
        let mut e = EscapeState::new();
        assert_eq!(e.feed(b'\\'), None);
        assert_eq!(e.feed(b'n'), Some(b'\n'));
        assert_eq!(e.feed(b'\\'), None);
        assert_eq!(e.feed(b't'), Some(b'\t'));
    }

    #[test]
    fn escape_hex() {
        let mut e = EscapeState::new();
        for &b in br"\x41".iter() {
            let _ = e.feed(b);
        }
        // Re-run, capturing only the final byte:
        let mut e = EscapeState::new();
        let out: Vec<u8> = br"\x41".iter().filter_map(|&b| e.feed(b)).collect();
        assert_eq!(out, vec![b'A']);
    }

    #[test]
    fn passthrough_when_not_escape() {
        let mut e = EscapeState::new();
        assert_eq!(e.feed(b'A'), Some(b'A'));
        assert_eq!(e.feed(b'1'), Some(b'1'));
    }
}
