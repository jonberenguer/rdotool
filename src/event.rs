//! The `input_event` struct and the small set of event-type / code
//! constants used outside the keyboard map.
//!
//! All values come from `<linux/input-event-codes.h>` and are part of the
//! kernel's stable uapi.

use libc::timeval;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct InputEvent {
    pub time: timeval,
    pub type_: u16,
    pub code: u16,
    pub value: i32,
}

impl InputEvent {
    pub const fn new(type_: u16, code: u16, value: i32) -> Self {
        Self {
            time: timeval {
                tv_sec: 0,
                tv_usec: 0,
            },
            type_,
            code,
            value,
        }
    }

    pub const fn syn() -> Self {
        Self::new(EV_SYN, SYN_REPORT, 0)
    }

    /// View the event as raw bytes for socket transmission.
    pub fn as_bytes(&self) -> &[u8] {
        // SAFETY: `InputEvent` is `#[repr(C)]` and contains only POD fields.
        unsafe {
            std::slice::from_raw_parts(
                self as *const Self as *const u8,
                std::mem::size_of::<Self>(),
            )
        }
    }
}

pub const EV_SYN: u16 = 0x00;
pub const EV_KEY: u16 = 0x01;
pub const EV_REL: u16 = 0x02;
pub const EV_ABS: u16 = 0x03;

pub const SYN_REPORT: u16 = 0;

pub const REL_X: u16 = 0x00;
pub const REL_Y: u16 = 0x01;
pub const REL_HWHEEL: u16 = 0x06;
pub const REL_WHEEL: u16 = 0x08;

pub const ABS_X: u16 = 0x00;
pub const ABS_Y: u16 = 0x01;
pub const ABS_PRESSURE: u16 = 0x18;
pub const ABS_MT_SLOT: u16 = 0x2f;
pub const ABS_MT_POSITION_X: u16 = 0x35;
pub const ABS_MT_POSITION_Y: u16 = 0x36;
pub const ABS_MT_TRACKING_ID: u16 = 0x39;
pub const ABS_MT_PRESSURE: u16 = 0x3a;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_event_is_24_bytes_on_lp64() {
        // Sanity check: same wire size as the C struct on x86_64 / aarch64.
        assert_eq!(std::mem::size_of::<InputEvent>(), 24);
    }
}
