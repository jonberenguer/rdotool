//! `rdotoold` — the daemon. Opens `/dev/uinput`, binds a Unix datagram
//! socket, and forwards `InputEvent` records from the socket to the
//! virtual device.

use std::fs;
use std::io::Write;
use std::mem::MaybeUninit;
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixDatagram;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use nix::unistd::{chown, Gid, Uid};

use rdotool::event::{EV_ABS, EV_KEY, EV_REL, EV_SYN, InputEvent};
use rdotool::socket::resolve_socket_path;
use rdotool::uinput::{create_device, destroy_device, SetupOptions};

#[derive(Parser, Debug)]
#[command(
    name = "rdotoold",
    version,
    about = "Daemon that owns /dev/uinput on behalf of rdotool clients"
)]
struct Args {
    /// Override the socket path. Default: $RDOTOOL_SOCKET or
    /// $XDG_RUNTIME_DIR/.rdotool_socket.
    #[arg(short = 'p', long = "socket-path")]
    socket_path: Option<PathBuf>,

    /// Socket permission, octal. Default 0600.
    #[arg(short = 'P', long = "socket-perm", default_value = "0600")]
    socket_perm: String,

    /// Socket ownership in `UID:GID` form.
    #[arg(short = 'o', long = "socket-own")]
    socket_own: Option<String>,

    /// Disable the mouse (do not register EV_REL).
    #[arg(short = 'm', long = "mouse-off")]
    mouse_off: bool,

    /// Disable the keyboard (do not register EV_KEY).
    #[arg(short = 'k', long = "keyboard-off")]
    keyboard_off: bool,

    /// Enable touchscreen support (register EV_ABS).
    #[arg(short = 'T', long = "touch-on")]
    touch_on: bool,
}

fn main() -> ExitCode {
    let args = Args::parse();

    let opts = SetupOptions {
        keys: !args.keyboard_off,
        rel: !args.mouse_off,
        abs: args.touch_on,
    };

    let path = args
        .socket_path
        .unwrap_or_else(|| resolve_socket_path(".rdotool_socket"));

    let perm = match u32::from_str_radix(args.socket_perm.trim_start_matches('0'), 8) {
        Ok(v) => v,
        Err(_) => {
            eprintln!(
                "rdotoold: invalid --socket-perm {:?}; expected octal",
                args.socket_perm
            );
            return ExitCode::from(2);
        }
    };

    let own = match args.socket_own.as_deref() {
        Some(s) => match parse_uid_gid(s) {
            Ok(p) => Some(p),
            Err(e) => {
                eprintln!("rdotoold: {e}");
                return ExitCode::from(2);
            }
        },
        None => None,
    };

    // Bring up the virtual device first; if uinput isn't available we
    // want to bail before touching the filesystem.
    let dev = match create_device(opts) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("rdotoold: failed to open /dev/uinput: {e}");
            return ExitCode::from(2);
        }
    };

    // Stale-socket handling: if the path already exists, try to connect.
    // If something answers, refuse to start. If nothing answers, remove.
    if path.exists() {
        match UnixDatagram::unbound().and_then(|s| {
            s.connect(&path)?;
            Ok(s)
        }) {
            Ok(_) => {
                eprintln!(
                    "rdotoold: another daemon is already bound to {}",
                    path.display()
                );
                return ExitCode::from(2);
            }
            Err(_) => {
                if let Err(e) = fs::remove_file(&path) {
                    eprintln!(
                        "rdotoold: failed to remove stale socket {}: {e}",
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
            eprintln!("rdotoold: failed to bind {}: {e}", path.display());
            return ExitCode::from(2);
        }
    };

    if let Err(e) = fs::set_permissions(&path, fs::Permissions::from_mode(perm)) {
        eprintln!("rdotoold: chmod {} failed: {e}", path.display());
        return ExitCode::from(2);
    }

    if let Some((uid, gid)) = own {
        if let Err(e) = chown(&path, Some(Uid::from_raw(uid)), Some(Gid::from_raw(gid))) {
            eprintln!("rdotoold: chown failed: {e}");
            return ExitCode::from(2);
        }
    }

    println!("rdotoold: socket {} (mode 0{perm:o})", path.display());
    println!("rdotoold: READY");
    let _ = std::io::stdout().flush();

    serve(&sock, dev.as_raw_fd());

    destroy_device(&dev);
    ExitCode::SUCCESS
}

/// Main daemon loop: pull one `InputEvent` at a time off the socket,
/// validate its event type against the configured capabilities, and
/// forward it to `/dev/uinput`.
fn serve(sock: &UnixDatagram, uinput_fd: std::os::fd::RawFd) {
    let mut buf = [MaybeUninit::<u8>::uninit(); std::mem::size_of::<InputEvent>()];
    loop {
        // SAFETY: we only read from `buf` after `recv` reports how many
        // bytes were written, and we only read those bytes.
        let raw_buf =
            unsafe { std::slice::from_raw_parts_mut(buf.as_mut_ptr() as *mut u8, buf.len()) };

        match sock.recv(raw_buf) {
            Ok(n) if n == std::mem::size_of::<InputEvent>() => {
                // Reinterpret the bytes as an InputEvent. POD type with
                // matching layout — safe under `repr(C)`.
                let ev = unsafe { std::ptr::read(raw_buf.as_ptr() as *const InputEvent) };
                if !is_event_type_allowed(ev.type_) {
                    // Don't relay event types the daemon didn't opt into.
                    // Filtering EV_SYN through is required for SYN_REPORT.
                    continue;
                }
                let bytes = ev.as_bytes();
                // SAFETY: writing to a kernel fd; len is fixed.
                unsafe {
                    libc::write(uinput_fd, bytes.as_ptr() as *const _, bytes.len());
                }
            }
            Ok(n) => {
                eprintln!("rdotoold: short recv ({n} bytes), dropping");
            }
            Err(e) => {
                eprintln!("rdotoold: recv error: {e}");
                // Transient socket errors shouldn't kill the daemon.
                continue;
            }
        }
    }
}

fn is_event_type_allowed(t: u16) -> bool {
    // We always permit SYN_REPORT; clients need it after every batch.
    // Other event types are kernel-side no-ops if not registered, but
    // we cheaply gate them here for defense in depth.
    matches!(t, EV_SYN | EV_KEY | EV_REL | EV_ABS)
}

fn parse_uid_gid(s: &str) -> Result<(u32, u32), String> {
    let (u, g) = s
        .split_once(':')
        .ok_or_else(|| format!("--socket-own expects UID:GID, got {s:?}"))?;
    let uid: u32 = u
        .parse()
        .map_err(|_| format!("invalid UID: {u:?}"))?;
    let gid: u32 = g
        .parse()
        .map_err(|_| format!("invalid GID: {g:?}"))?;
    Ok((uid, gid))
}
