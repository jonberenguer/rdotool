//! `click` — emit mouse button events.
//!
//! Each positional argument is a hex byte. The low nibble selects the
//! button (`BTN_LEFT + n`); the high nibble's two bits choose
//! press / release / both:
//!
//!   0x40 — press (button down)
//!   0x80 — release (button up)
//!   0xc0 — full click (down then up)
//!   0x00 — no event, just a delay (legacy "extra sleep" idiom)

use std::thread;
use std::time::Duration;

use clap::Args;

use crate::backend::Backend;
use crate::keycodes::BTN_LEFT;
use crate::{Error, Result};

#[derive(Args, Debug)]
pub struct ClickArgs {
    /// Repeat the entire button sequence this many times.
    #[arg(short = 'r', long = "repeat", default_value_t = 1)]
    pub repeat: u32,

    /// Delay in milliseconds between input events. A full click delays twice.
    #[arg(short = 'D', long = "next-delay", default_value_t = 25)]
    pub next_delay_ms: u32,

    /// Press and release on every button regardless of the high-nibble flags.
    #[arg(short = 'P', long = "press-release", default_value_t = false)]
    pub press_release: bool,

    /// Mouse buttons. See module docs for the encoding.
    #[arg(required = true)]
    pub buttons: Vec<String>,
}

pub fn run(b: &mut dyn Backend, args: ClickArgs) -> Result<()> {
    let delay = Duration::from_millis(u64::from(args.next_delay_ms));

    let parsed: Vec<u32> = args
        .buttons
        .iter()
        .map(|s| parse_button(s))
        .collect::<Result<_>>()?;

    for _ in 0..args.repeat {
        for &raw in &parsed {
            // Low nibble selects a mouse button starting at BTN_LEFT
            // (0x110): 0 → LEFT, 1 → RIGHT, 2 → MIDDLE, 3 → SIDE, …
            // The earlier `| BTN_MISC` form mis-targeted BTN_0..BTN_F
            // (0x100..0x10f), which compositors and apps don't treat
            // as mouse-button events.
            let keycode = BTN_LEFT + (raw & 0xf) as u16;

            if args.press_release {
                b.emit_key(keycode, 1)?;
                b.sync()?;
                b.emit_key(keycode, 0)?;
                b.sync()?;
                thread::sleep(delay);
                continue;
            }

            let press = raw & 0x40 != 0;
            let release = raw & 0x80 != 0;

            if press {
                b.emit_key(keycode, 1)?;
                b.sync()?;
                thread::sleep(delay);
            }
            if release {
                b.emit_key(keycode, 0)?;
                b.sync()?;
                thread::sleep(delay);
            }
            if !press && !release {
                thread::sleep(delay);
            }
        }
    }

    Ok(())
}

/// Parse a button code in hex. The `0x` / `0X` prefix is optional.
fn parse_button(s: &str) -> Result<u32> {
    let trimmed = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")).unwrap_or(s);
    u32::from_str_radix(trimmed, 16)
        .map_err(|_| Error::InvalidArgument(format!("not a hex button code: {s}")))
}
