//! `key` — emit raw `KEYCODE:STATE` events.
//!
//! Each positional argument is `<code>:<state>` where `state` is `1`
//! (press) or `0` (release). Bare tokens with no colon are accepted too:
//! the trailing character is interpreted as the state (`0` → release,
//! anything else → press).

use std::thread;
use std::time::Duration;

use clap::Args;

use crate::backend::Backend;
use crate::{Error, Result};

#[derive(Args, Debug)]
pub struct KeyArgs {
    /// Delay between key events in ms.
    #[arg(short = 'd', long = "key-delay", default_value_t = 12)]
    pub key_delay_ms: u32,

    /// Keycode events in `code:state` form. `state` is `1` for press,
    /// `0` for release. Hex codes are accepted with a `0x` prefix.
    #[arg(required = true)]
    pub events: Vec<String>,
}

pub fn run(b: &mut dyn Backend, args: KeyArgs) -> Result<()> {
    let delay = Duration::from_millis(u64::from(args.key_delay_ms));

    for ev in &args.events {
        let (code_str, state_byte) = match ev.rsplit_once(':') {
            Some((c, s)) => (c, s),
            None => (ev.as_str(), &ev[ev.len().saturating_sub(1)..]),
        };

        let code = parse_keycode(code_str)?;
        let value: i32 = if state_byte.ends_with('0') { 0 } else { 1 };
        b.emit_key(code, value)?;
        b.sync()?;
        thread::sleep(delay);
    }
    Ok(())
}

fn parse_keycode(s: &str) -> Result<u16> {
    let (radix, body) = match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(rest) => (16, rest),
        None => (10, s),
    };
    u16::from_str_radix(body, radix)
        .map_err(|_| Error::InvalidArgument(format!("not a keycode: {s}")))
}
