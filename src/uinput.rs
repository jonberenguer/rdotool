//! `/dev/uinput` device setup. Used only by the daemon.
//!
//! All ioctls are declared here as inline nix macros so we don't pull in
//! a full uinput-bindings crate. Numbers and layout come from
//! `<linux/uinput.h>` (stable uapi).

use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;

use nix::{ioctl_none, ioctl_write_int, ioctl_write_ptr};

use crate::event::*;
use crate::keycodes::*;

// UINPUT_IOCTL_BASE is 'U' (0x55).
ioctl_write_int!(ui_set_evbit, b'U', 100);
ioctl_write_int!(ui_set_keybit, b'U', 101);
ioctl_write_int!(ui_set_relbit, b'U', 102);
ioctl_write_int!(ui_set_absbit, b'U', 103);
ioctl_write_ptr!(ui_dev_setup, b'U', 3, UinputSetup);
ioctl_none!(ui_dev_create, b'U', 1);
ioctl_none!(ui_dev_destroy, b'U', 2);

pub const UINPUT_MAX_NAME_SIZE: usize = 80;
pub const BUS_VIRTUAL: u16 = 0x06;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct InputId {
    pub bustype: u16,
    pub vendor: u16,
    pub product: u16,
    pub version: u16,
}

#[repr(C)]
pub struct UinputSetup {
    pub id: InputId,
    pub name: [u8; UINPUT_MAX_NAME_SIZE],
    pub ff_effects_max: u32,
}

/// Capability flags chosen at daemon startup. The daemon only enables the
/// event types it was asked to emit, so a client cannot make it inject,
/// e.g., absolute-axis events when only relative motion was requested.
#[derive(Clone, Copy)]
pub struct SetupOptions {
    pub keys: bool,
    pub rel: bool,
    pub abs: bool,
}

impl Default for SetupOptions {
    fn default() -> Self {
        Self {
            keys: true,
            rel: true,
            abs: false,
        }
    }
}

/// Open `/dev/uinput`, register the requested event ranges, and call
/// `UI_DEV_CREATE`. Returns the open file handle; dropping it will close
/// the device (and the kernel will then destroy the virtual device, unless
/// `UI_DEV_DESTROY` was already called).
pub fn create_device(opts: SetupOptions) -> io::Result<File> {
    let f = OpenOptions::new().write(true).open("/dev/uinput")?;
    let fd = f.as_raw_fd();

    unsafe {
        if opts.keys {
            ui_set_evbit(fd, u64::from(EV_KEY))?;
            // Register the full keycode range. The kernel doesn't care if
            // we claim more keys than the physical device actually has.
            for code in 1..=KEY_MAX {
                let _ = ui_set_keybit(fd, u64::from(code));
            }
            // Mouse buttons live in the BTN_* range.
            for code in BTN_MISC..BTN_LAST_PLUS_ONE {
                let _ = ui_set_keybit(fd, u64::from(code));
            }
        }

        if opts.rel {
            ui_set_evbit(fd, u64::from(EV_REL))?;
            for code in [REL_X, REL_Y, 0x02 /* REL_Z */, REL_HWHEEL, REL_WHEEL] {
                ui_set_relbit(fd, u64::from(code))?;
            }
        }

        if opts.abs {
            ui_set_evbit(fd, u64::from(EV_ABS))?;
            for code in [
                ABS_X,
                ABS_Y,
                ABS_MT_SLOT,
                ABS_MT_TRACKING_ID,
                ABS_MT_POSITION_X,
                ABS_MT_POSITION_Y,
                ABS_PRESSURE,
                ABS_MT_PRESSURE,
            ] {
                ui_set_absbit(fd, u64::from(code))?;
            }
        }

        let mut name = [0u8; UINPUT_MAX_NAME_SIZE];
        let label = b"rdotoold virtual device";
        name[..label.len()].copy_from_slice(label);

        let setup = UinputSetup {
            id: InputId {
                bustype: BUS_VIRTUAL,
                vendor: 0x2333,
                product: 0x6666,
                version: 1,
            },
            name,
            ff_effects_max: 0,
        };

        ui_dev_setup(fd, &setup)?;
        ui_dev_create(fd)?;
    }

    Ok(f)
}

/// Tell the kernel to tear down the virtual device. Best-effort; ignores
/// errors. Run from the daemon's shutdown path.
pub fn destroy_device(f: &File) {
    let fd = f.as_raw_fd();
    unsafe {
        let _ = ui_dev_destroy(fd);
    }
}
