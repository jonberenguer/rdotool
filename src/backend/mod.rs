//! Pluggable input backends.
//!
//! As of Phase 4 of the Wayland redesign there is only one backend
//! used by the `rdotool` client: [`Daemon`], a thin wrapper around a
//! Unix-datagram socket. The actual translation to uinput or libei
//! happens behind that socket in one of two daemons — `rdotoold` or
//! `rdotool-agent`. The client doesn't know which.
//!
//! `Libei` lives here too (gated by the `libei-agent` feature)
//! because `rdotool-agent` reuses the same `Backend` trait surface to
//! drive its libei session.
//!
//! Commands always call one or more `emit_*` followed by `sync()`.
//! Don't reorder — uinput tolerates intermediate flushes but libei
//! requires the frame to bound a logical group.

pub mod daemon;
#[cfg(feature = "libei-agent")]
pub mod libei;

pub use daemon::Daemon;
#[cfg(feature = "libei-agent")]
pub use libei::Libei;

use crate::Result;

pub trait Backend {
    /// Emit a key or button event (`EV_KEY` on uinput). `value` is
    /// `1` for press, `0` for release, `2` for autorepeat.
    fn emit_key(&mut self, code: u16, value: i32) -> Result<()>;

    /// Emit a relative-axis event (`EV_REL` on uinput).
    fn emit_rel(&mut self, axis: u16, value: i32) -> Result<()>;

    /// Emit an absolute-axis event (`EV_ABS` on uinput).
    fn emit_abs(&mut self, axis: u16, value: i32) -> Result<()>;

    /// Close the current batch. On uinput this is `SYN_REPORT`; on
    /// libei this becomes a `frame()` request on each active device.
    fn sync(&mut self) -> Result<()>;
}
