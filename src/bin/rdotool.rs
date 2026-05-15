//! `rdotool` — the client. Connects to a daemon over a Unix datagram
//! socket and dispatches a subcommand.
//!
//! As of Phase 4 the client speaks one wire protocol (24-byte
//! `input_event` records over `SOCK_DGRAM`) and doesn't care which
//! daemon is listening:
//!
//! - `rdotool-agent` on a Wayland desktop session → libei via the
//!   XDG `RemoteDesktop` portal (default for GNOME / KDE).
//! - `rdotoold` on a TTY, Sway / Hyprland, or anywhere `/dev/uinput`
//!   is available → kernel input layer directly.
//!
//! The client itself has no libei or uinput dependencies.

use std::process::ExitCode;

use clap::{Parser, Subcommand};

use rdotool::backend::Daemon;
use rdotool::commands::{click, key, mousemove, stdin_cmd, type_cmd};
use rdotool::socket::{connect_client, resolve_socket_path};

#[derive(Parser, Debug)]
#[command(
    name = "rdotool",
    version,
    about = "Linux input automation client",
    long_about = "rdotool synthesises input events. It connects to whichever\
                  daemon is bound to its socket — `rdotool-agent` for libei\
                  on Wayland desktops (default), or `rdotoold` for uinput on\
                  TTYs / wlroots compositors. Set RDOTOOL_SOCKET to override\
                  the default path."
)]
struct Cli {
    #[command(subcommand)]
    cmd: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Click mouse buttons.
    Click(click::ClickArgs),
    /// Move the pointer or wheel.
    Mousemove(mousemove::MousemoveArgs),
    /// Type a string by emitting key events.
    Type(type_cmd::TypeArgs),
    /// Emit raw `keycode:state` events.
    Key(key::KeyArgs),
    /// Forward stdin keystrokes through the virtual keyboard.
    Stdin(stdin_cmd::StdinArgs),
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let path = resolve_socket_path(".rdotool_socket");

    let sock = match connect_client(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("rdotool: {e}");
            eprintln!(
                "rdotool: is a daemon running? expected socket at {}",
                path.display()
            );
            eprintln!(
                "rdotool: start `rdotool-agent` (Wayland desktop) or `rdotoold` (uinput) first."
            );
            return ExitCode::from(2);
        }
    };
    let mut backend = Daemon::new(sock);

    let res = match cli.cmd {
        Command::Click(a) => click::run(&mut backend, a),
        Command::Mousemove(a) => mousemove::run(&mut backend, a),
        Command::Type(a) => type_cmd::run(&mut backend, a),
        Command::Key(a) => key::run(&mut backend, a),
        Command::Stdin(a) => stdin_cmd::run(&mut backend, a),
    };

    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("rdotool: {e}");
            ExitCode::from(1)
        }
    }
}
