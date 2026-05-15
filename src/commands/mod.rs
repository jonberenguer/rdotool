//! Subcommand implementations for the `rdotool` client.
//!
//! Each module exports a clap-derive `Args` struct and a `run` function
//! that takes the connected `UnixDatagram` and performs the events.

pub mod click;
pub mod key;
pub mod mousemove;
pub mod stdin_cmd;
pub mod type_cmd;
