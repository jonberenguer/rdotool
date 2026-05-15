//! Shared library code for the `rdotool` client and `rdotoold` daemon.
//!
//! Wire protocol: a Unix `SOCK_DGRAM` socket carrying raw
//! `struct input_event` records. The daemon forwards them verbatim to
//! `/dev/uinput`.

pub mod backend;
pub mod commands;
pub mod event;
pub mod keycodes;
pub mod keymap;
pub mod socket;
pub mod uinput;

use std::io;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("io error: {0}")]
    Io(#[from] io::Error),

    #[error("nix error: {0}")]
    Nix(#[from] nix::Error),

    #[error("invalid argument: {0}")]
    InvalidArgument(String),

    #[error("daemon not reachable at `{path}`: {source}")]
    DaemonUnreachable { path: String, source: io::Error },
}

pub type Result<T> = std::result::Result<T, Error>;
