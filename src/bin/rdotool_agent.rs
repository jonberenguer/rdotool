//! `rdotool-agent` — per-user libei translator.
//!
//! Opens a libei sender session through the XDG `RemoteDesktop`
//! portal at startup, then binds an `AF_UNIX SOCK_DGRAM` socket and
//! translates incoming 24-byte `input_event` records into libei
//! requests. The `rdotool` client talks to this daemon the same way
//! it talks to `rdotoold` — same wire protocol, same socket path.
//!
//! Holding the libei session for the user's whole login session has
//! two upsides over connecting per invocation:
//!
//! 1. No portal handshake / consent overhead per `rdotool` call.
//! 2. The libei virtual pointer's logical position persists across
//!    `rdotool` invocations, so `rdotool mousemove ... && rdotool
//!    click ...` lands the click at the post-move position rather
//!    than at the device's initial origin.

use std::fs;
use std::io::Write;
use std::mem::MaybeUninit;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixDatagram;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use nix::unistd::{chown, Gid, Uid};

use rdotool::backend::{Backend, Libei};
use rdotool::event::{EV_ABS, EV_KEY, EV_REL, EV_SYN, InputEvent};
use rdotool::socket::resolve_socket_path;

#[derive(Parser, Debug)]
#[command(
    name = "rdotool-agent",
    version,
    about = "Per-user libei input translator for rdotool clients"
)]
struct Args {
    /// Override the socket path. Default: $RDOTOOL_SOCKET or
    /// $XDG_RUNTIME_DIR/.rdotool_socket.
    #[arg(short = 'p', long = "socket-path")]
    socket_path: Option<PathBuf>,

    /// Socket permission, octal. Default 0600.
    #[arg(short = 'P', long = "socket-perm", default_value = "0600")]
    socket_perm: String,

    /// Socket ownership in `UID:GID` form. Rarely needed for a
    /// per-user agent; provided for parity with `rdotoold`.
    #[arg(short = 'o', long = "socket-own")]
    socket_own: Option<String>,
}

fn main() -> ExitCode {
    let args = Args::parse();

    let path = args
        .socket_path
        .unwrap_or_else(|| resolve_socket_path(".rdotool_socket"));

    let perm = match u32::from_str_radix(args.socket_perm.trim_start_matches('0'), 8) {
        Ok(v) => v,
        Err(_) => {
            eprintln!(
                "rdotool-agent: invalid --socket-perm {:?}; expected octal",
                args.socket_perm
            );
            return ExitCode::from(2);
        }
    };

    let own = match args.socket_own.as_deref() {
        Some(s) => match parse_uid_gid(s) {
            Ok(p) => Some(p),
            Err(e) => {
                eprintln!("rdotool-agent: {e}");
                return ExitCode::from(2);
            }
        },
        None => None,
    };

    // Open the libei session first. If the portal denies us or the
    // user denies the consent dialog, we want to fail before binding
    // a socket that nobody can usefully connect to.
    let mut libei = match Libei::connect() {
        Ok(l) => l,
        Err(e) => {
            eprintln!("rdotool-agent: libei setup failed: {e}");
            return ExitCode::from(2);
        }
    };

    // Stale-socket handling: mirror rdotoold. If something answers,
    // refuse to start. If nothing answers, remove and rebind.
    if path.exists() {
        match UnixDatagram::unbound().and_then(|s| {
            s.connect(&path)?;
            Ok(s)
        }) {
            Ok(_) => {
                eprintln!(
                    "rdotool-agent: another daemon is already bound to {}",
                    path.display()
                );
                return ExitCode::from(2);
            }
            Err(_) => {
                if let Err(e) = fs::remove_file(&path) {
                    eprintln!(
                        "rdotool-agent: failed to remove stale socket {}: {e}",
                        path.display()
                    );
                    return ExitCode::from(2);
                }
            }
        }
    }

    let sock = match UnixDatagram::bind(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("rdotool-agent: failed to bind {}: {e}", path.display());
            return ExitCode::from(2);
        }
    };

    if let Err(e) = fs::set_permissions(&path, fs::Permissions::from_mode(perm)) {
        eprintln!("rdotool-agent: chmod {} failed: {e}", path.display());
        return ExitCode::from(2);
    }

    if let Some((uid, gid)) = own {
        if let Err(e) = chown(&path, Some(Uid::from_raw(uid)), Some(Gid::from_raw(gid))) {
            eprintln!("rdotool-agent: chown failed: {e}");
            return ExitCode::from(2);
        }
    }

    println!(
        "rdotool-agent: socket {} (mode 0{perm:o})",
        path.display()
    );
    println!("rdotool-agent: READY");
    let _ = std::io::stdout().flush();

    serve(&sock, &mut libei);

    // Best-effort socket cleanup. Drop on `libei` handles
    // stop_emulating + flush.
    let _ = fs::remove_file(&path);
    ExitCode::SUCCESS
}

/// Main translator loop. One `InputEvent` at a time off the socket,
/// dispatched to the libei backend.
fn serve(sock: &UnixDatagram, libei: &mut Libei) {
    let mut buf = [MaybeUninit::<u8>::uninit(); std::mem::size_of::<InputEvent>()];
    loop {
        // SAFETY: we only read from `buf` after `recv` reports how
        // many bytes were written, and we only read those bytes.
        let raw_buf =
            unsafe { std::slice::from_raw_parts_mut(buf.as_mut_ptr() as *mut u8, buf.len()) };

        match sock.recv(raw_buf) {
            Ok(n) if n == std::mem::size_of::<InputEvent>() => {
                let ev = unsafe { std::ptr::read(raw_buf.as_ptr() as *const InputEvent) };
                if let Err(e) = dispatch(libei, &ev) {
                    eprintln!(
                        "rdotool-agent: dispatch error (type={:#x} code={:#x} val={}): {e}",
                        ev.type_, ev.code, ev.value
                    );
                    // Don't kill the agent on a single bad event —
                    // the client gets an error via its own missing
                    // event, but a long-lived session shouldn't die
                    // because of one malformed request.
                }
            }
            Ok(n) => {
                eprintln!("rdotool-agent: short recv ({n} bytes), dropping");
            }
            Err(e) => {
                eprintln!("rdotool-agent: recv error: {e}");
                continue;
            }
        }
    }
}

fn dispatch(libei: &mut Libei, ev: &InputEvent) -> rdotool::Result<()> {
    // Defense in depth: same whitelist `rdotoold` applies. Events
    // outside this set are silently dropped — they're either
    // protocol violations from a broken client or no-ops the libei
    // backend would reject anyway.
    match ev.type_ {
        EV_SYN => libei.sync(),
        EV_KEY => libei.emit_key(ev.code, ev.value),
        EV_REL => libei.emit_rel(ev.code, ev.value),
        EV_ABS => libei.emit_abs(ev.code, ev.value),
        _ => Ok(()),
    }
}

fn parse_uid_gid(s: &str) -> Result<(u32, u32), String> {
    let (u, g) = s
        .split_once(':')
        .ok_or_else(|| format!("--socket-own expects UID:GID, got {s:?}"))?;
    let uid: u32 = u.parse().map_err(|_| format!("invalid UID: {u:?}"))?;
    let gid: u32 = g.parse().map_err(|_| format!("invalid GID: {g:?}"))?;
    Ok((uid, gid))
}
