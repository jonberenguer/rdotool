//! Default socket-path resolution and small `UnixDatagram` helpers shared
//! by the client and the daemon.
//!
//! Resolution order:
//!
//! 1. `$RDOTOOL_SOCKET`
//! 2. `$XDG_RUNTIME_DIR/.rdotool_socket`
//! 3. `/tmp/.rdotool_socket`

use std::env;
use std::io;
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};

use crate::event::InputEvent;
use crate::{Error, Result};

/// Resolve which socket path the client should connect to / the daemon
/// should bind. The `default_basename` parameter is used for steps 3 and 4.
pub fn resolve_socket_path(default_basename: &str) -> PathBuf {
    if let Ok(p) = env::var("RDOTOOL_SOCKET") {
        if !p.is_empty() {
            return PathBuf::from(p);
        }
    }
    if let Ok(xdg) = env::var("XDG_RUNTIME_DIR") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join(default_basename);
        }
    }
    PathBuf::from("/tmp").join(default_basename)
}

/// Open a client-side datagram socket connected to `path`.
///
/// Wraps connect errors with a descriptive variant so the CLI can print a
/// hint about whether the daemon is running.
pub fn connect_client(path: &Path) -> Result<UnixDatagram> {
    let sock = UnixDatagram::unbound()?;
    sock.connect(path)
        .map_err(|source| Error::DaemonUnreachable {
            path: path.display().to_string(),
            source,
        })?;
    Ok(sock)
}

/// Send a single `InputEvent` to the daemon.
///
/// Short writes are not possible on `SOCK_DGRAM` — either the whole
/// message is delivered or `send` fails — but we still treat a return
/// value other than `sizeof(InputEvent)` as an error.
pub fn send_event(sock: &UnixDatagram, ev: &InputEvent) -> io::Result<()> {
    let bytes = ev.as_bytes();
    let n = sock.send(bytes)?;
    if n != bytes.len() {
        return Err(io::Error::new(
            io::ErrorKind::Other,
            format!("short send: {n} of {} bytes", bytes.len()),
        ));
    }
    Ok(())
}
