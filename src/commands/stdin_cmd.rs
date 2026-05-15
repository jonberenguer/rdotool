//! `stdin` — forward stdin keystrokes through the virtual keyboard.
//!
//! Puts the terminal into raw / no-echo mode for the duration. Unlike
//! the original C version, the terminal is restored on SIGTERM and SIGHUP
//! in addition to SIGINT.

use std::io::{self, Read};
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

use clap::Args;
use nix::sys::signal::{sigaction, SaFlags, SigAction, SigHandler, SigSet, Signal};

use crate::backend::Backend;
use crate::commands::type_cmd::emit_keystroke;
use crate::keymap::{map_csi_byte, map_stdin_byte};
use crate::{Error, Result};

/// `libc::termios` is a POD C struct; wrap it so we can stash a copy in a
/// `static OnceLock` (the nix `Termios` newtype wraps a `RefCell` and is
/// therefore `!Sync`).
#[derive(Clone, Copy)]
struct TermiosCopy(libc::termios);

// SAFETY: `libc::termios` contains only integer fields and small POD arrays.
// We treat the static copy as immutable after `OnceLock::set`.
unsafe impl Sync for TermiosCopy {}

#[derive(Args, Debug)]
pub struct StdinArgs {
    /// Hold each key for this many ms between down and up. Default 20.
    #[arg(short = 'H', long = "key-hold", default_value_t = 20)]
    pub key_hold_ms: u32,

    /// Delay between successive keystrokes, in ms. Default 20.
    #[arg(short = 'd', long = "key-delay", default_value_t = 20)]
    pub key_delay_ms: u32,
}

/// Snapshot of the original terminal settings, captured in `run` and
/// restored from any signal handler or atexit hook.
static ORIGINAL_TIO: OnceLock<TermiosCopy> = OnceLock::new();

pub fn run(b: &mut dyn Backend, args: StdinArgs) -> Result<()> {
    let stdin_fd = libc::STDIN_FILENO;

    let mut old: libc::termios = unsafe { std::mem::zeroed() };
    // SAFETY: stdin fd is valid for the lifetime of the process; `old` is
    // a stack-local destination of the right type.
    if unsafe { libc::tcgetattr(stdin_fd, &mut old) } != 0 {
        return Err(Error::Io(io::Error::last_os_error()));
    }
    let _ = ORIGINAL_TIO.set(TermiosCopy(old));

    let mut raw = old;
    raw.c_lflag &= !(libc::ICANON | libc::ECHO);
    if unsafe { libc::tcsetattr(stdin_fd, libc::TCSANOW, &raw) } != 0 {
        return Err(Error::Io(io::Error::last_os_error()));
    }

    // Install signal handlers that restore termios before exiting.
    install_restore_handlers();

    let hold = Duration::from_millis(u64::from(args.key_hold_ms));
    let delay = Duration::from_millis(u64::from(args.key_delay_ms));

    let mut reader = io::stdin().lock();
    let mut buf = [0u8; 3];

    let result: Result<()> = loop {
        match reader.read(&mut buf) {
            Ok(0) => break Ok(()), // EOF
            Ok(n) => {
                if n >= 3 && buf[0] == 0x1b && buf[1] == b'[' {
                    if let Some(kd) = map_csi_byte(buf[2]) {
                        emit_keystroke(b, kd, hold)?;
                    }
                } else if let Some(kd) = map_stdin_byte(buf[0]) {
                    emit_keystroke(b, kd, hold)?;
                }
                thread::sleep(delay);
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => break Err(e.into()),
        }
        buf = [0; 3];
    };

    // Best-effort restore.
    if let Some(orig) = ORIGINAL_TIO.get() {
        unsafe {
            libc::tcsetattr(stdin_fd, libc::TCSANOW, &orig.0);
        }
    }

    result
}

extern "C" fn restore_and_exit(_: libc::c_int) {
    // Only async-signal-safe calls below: tcsetattr and _exit.
    if let Some(orig) = ORIGINAL_TIO.get() {
        unsafe {
            libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &orig.0);
        }
    }
    // Skip atexit handlers — std::process::exit is not async-signal-safe.
    unsafe { libc::_exit(0) };
}

fn install_restore_handlers() {
    let handler = SigAction::new(
        SigHandler::Handler(restore_and_exit),
        SaFlags::empty(),
        SigSet::empty(),
    );
    // SAFETY: signal handlers are global state; we install the same
    // async-signal-safe handler for each fatal signal. Errors are
    // intentionally ignored — a missing handler is not worth aborting for.
    unsafe {
        let _ = sigaction(Signal::SIGINT, &handler);
        let _ = sigaction(Signal::SIGTERM, &handler);
        let _ = sigaction(Signal::SIGHUP, &handler);
    }
}
