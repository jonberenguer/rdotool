//! `Backend` impl that emits 24-byte `input_event` records over an
//! `AF_UNIX SOCK_DGRAM` socket. Used by the `rdotool` client to talk
//! to either daemon — `rdotoold` (which forwards the bytes to
//! `/dev/uinput`) or `rdotool-agent` (which translates them into
//! libei requests over the XDG `RemoteDesktop` portal).
//!
//! The wire format is identical on both sides; this file knows
//! nothing about which translator is listening.

use std::os::unix::net::UnixDatagram;

use super::Backend;
use crate::event::{InputEvent, EV_ABS, EV_KEY, EV_REL};
use crate::socket::send_event;
use crate::Result;

pub struct Daemon {
    sock: UnixDatagram,
}

impl Daemon {
    pub fn new(sock: UnixDatagram) -> Self {
        Self { sock }
    }
}

impl Backend for Daemon {
    fn emit_key(&mut self, code: u16, value: i32) -> Result<()> {
        send_event(&self.sock, &InputEvent::new(EV_KEY, code, value))?;
        Ok(())
    }

    fn emit_rel(&mut self, axis: u16, value: i32) -> Result<()> {
        send_event(&self.sock, &InputEvent::new(EV_REL, axis, value))?;
        Ok(())
    }

    fn emit_abs(&mut self, axis: u16, value: i32) -> Result<()> {
        send_event(&self.sock, &InputEvent::new(EV_ABS, axis, value))?;
        Ok(())
    }

    fn sync(&mut self) -> Result<()> {
        send_event(&self.sock, &InputEvent::syn())?;
        Ok(())
    }
}
