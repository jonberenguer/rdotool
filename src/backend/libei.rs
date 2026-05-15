//! `Backend` impl that drives a libei sender session obtained from
//! the XDG `RemoteDesktop` portal. The only path that reaches default
//! GNOME / KDE Plasma on Wayland.
//!
//! Scope: keyboard + pointer + button + scroll. `emit_abs` still
//! errors — absolute axes need a separate `PointerAbsolute` capability
//! and a different frame model; will land when a subcommand actually
//! needs it.
//!
//! Threading: the dbus / zbus connection that ashpd opens for the
//! portal is owned by a tokio multi-thread runtime held in this
//! struct. The runtime is constructed once during `connect()` and
//! stays alive for the lifetime of the backend so the dbus background
//! task keeps polling — closing it would tear down the server-side
//! libei session.
//!
//! After the portal hands us the libei fd we switch to **sync** reis
//! (`handshake_blocking` + `EiConvertEventIterator`). All emit
//! operations on `ei::Keyboard` / `ei::Pointer` / `ei::Button` /
//! `ei::Scroll` are sync (they push to the wire buffer); we flush via
//! `connection.flush()`. Per libei: `motion_relative`, `scroll`, and
//! `scroll_discrete` are each one-per-frame, so `emit_rel` accumulates
//! into pending state that `sync()` flushes as a single request.

use std::fs;
use std::io::Write;
use std::os::fd::OwnedFd;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use ashpd::desktop::remote_desktop::{DeviceType, RemoteDesktop};
use ashpd::desktop::{PersistMode, Session};
use ashpd::WindowIdentifier;
use reis::ei::{self, button::ButtonState, handshake::ContextType, keyboard::KeyState};
use reis::event::{Connection, DeviceCapability, EiConvertEventIterator, EiEvent};

use super::Backend;
use crate::event::{REL_HWHEEL, REL_WHEEL, REL_X, REL_Y};
use crate::keycodes::BTN_MISC;
use crate::{Error, Result};

/// 120 wire units per discrete scroll click. Matches the de-facto
/// Windows / Wayland convention and what the libei spec calls "one
/// logical scroll unit".
const SCROLL_UNITS_PER_CLICK: i32 = 120;

pub struct Libei {
    /// Multi-thread tokio runtime that owns ashpd's zbus connection.
    /// Must outlive the libei session — see module docs.
    _rt: tokio::runtime::Runtime,
    /// Kept alive so the portal session isn't garbage-collected and
    /// so its dbus connection (held by the proxy underneath) lives
    /// for the duration of the libei session.
    _portal: PortalHold,

    connection: Connection,
    /// Event iterator. Drained only during `connect()` to discover
    /// devices; never iterated again. Held to keep the read half of
    /// the libei socket alive.
    _iter: EiConvertEventIterator,

    /// Keyboard interface + the device it belongs to.
    keyboard: Option<(ei::Keyboard, reis::event::Device)>,
    keyboard_emulating: bool,

    /// Pointer-class interfaces. They typically come from a single
    /// device the server creates when we bind Pointer/Button/Scroll;
    /// we treat that device as a unit for `start_emulating` / `frame`.
    pointer: Option<ei::Pointer>,
    button: Option<ei::Button>,
    scroll: Option<ei::Scroll>,
    pointer_device: Option<reis::event::Device>,
    pointer_emulating: bool,

    /// Bumped on every `start_emulating` so the server can order
    /// emulation runs.
    sequence: u32,

    /// Coalesced relative pointer motion; flushed at `sync()`.
    pending_rel: (f32, f32),
    /// Coalesced discrete scroll, in libei wire units
    /// (120 per click; see `SCROLL_UNITS_PER_CLICK`).
    pending_scroll: (i32, i32),
}

struct PortalHold {
    _proxy: RemoteDesktop<'static>,
    _session: Session<'static, RemoteDesktop<'static>>,
}

impl Libei {
    /// Open the XDG portal, get a libei fd, run the sender handshake,
    /// and wait for keyboard + pointer devices. **Pops a consent
    /// dialog the first time per session.**
    pub fn connect() -> Result<Self> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(1)
            .build()
            .map_err(Error::Io)?;

        let (portal, fd) = rt.block_on(portal_connect())?;

        let stream = UnixStream::from(fd);
        let ctx = ei::Context::new(stream).map_err(Error::Io)?;
        ctx.flush().ok();

        let (connection, mut iter) = ctx
            .handshake_blocking("rdotool", ContextType::Sender)
            .map_err(reis_err)?;

        let discovered = wait_for_devices(&connection, &mut iter)?;

        Ok(Self {
            _rt: rt,
            _portal: portal,
            connection,
            _iter: iter,
            keyboard: discovered.keyboard,
            keyboard_emulating: false,
            pointer: discovered.pointer,
            button: discovered.button,
            scroll: discovered.scroll,
            pointer_device: discovered.pointer_device,
            pointer_emulating: false,
            sequence: 1,
            pending_rel: (0.0, 0.0),
            pending_scroll: (0, 0),
        })
    }

    fn ensure_keyboard_emulating(&mut self) -> Result<()> {
        let (_, dev) = self
            .keyboard
            .as_ref()
            .ok_or_else(|| Error::InvalidArgument("libei: no keyboard device".into()))?;
        if !self.keyboard_emulating {
            dev.device()
                .start_emulating(self.connection.serial(), self.sequence);
            self.sequence = self.sequence.wrapping_add(1);
            self.keyboard_emulating = true;
        }
        Ok(())
    }

    fn ensure_pointer_emulating(&mut self) -> Result<()> {
        let dev = self
            .pointer_device
            .as_ref()
            .ok_or_else(|| Error::InvalidArgument("libei: no pointer device".into()))?;
        if !self.pointer_emulating {
            dev.device()
                .start_emulating(self.connection.serial(), self.sequence);
            self.sequence = self.sequence.wrapping_add(1);
            self.pointer_emulating = true;
        }
        Ok(())
    }
}

impl Backend for Libei {
    fn emit_key(&mut self, code: u16, value: i32) -> Result<()> {
        if code >= BTN_MISC {
            self.ensure_pointer_emulating()?;
            let button = self.button.as_ref().ok_or_else(|| {
                Error::InvalidArgument(
                    "libei backend: Button capability not granted by compositor"
                        .into(),
                )
            })?;
            let state = if value == 0 {
                ButtonState::Released
            } else {
                ButtonState::Press
            };
            button.button(u32::from(code), state);
        } else {
            self.ensure_keyboard_emulating()?;
            // `unwrap` safe: ensure_keyboard_emulating errored if None.
            let (kb, _) = self.keyboard.as_ref().unwrap();
            let state = if value == 0 {
                KeyState::Released
            } else {
                KeyState::Press
            };
            kb.key(u32::from(code), state);
        }
        Ok(())
    }

    fn emit_rel(&mut self, axis: u16, value: i32) -> Result<()> {
        // libei is "at most one per frame" for motion_relative /
        // scroll / scroll_discrete. We accumulate into pending state
        // here and emit a single request per active axis at sync().
        match axis {
            REL_X => {
                self.ensure_pointer_emulating()?;
                self.pending_rel.0 += value as f32;
            }
            REL_Y => {
                self.ensure_pointer_emulating()?;
                self.pending_rel.1 += value as f32;
            }
            REL_HWHEEL => {
                self.ensure_pointer_emulating()?;
                self.pending_scroll.0 = self
                    .pending_scroll
                    .0
                    .saturating_add(value.saturating_mul(SCROLL_UNITS_PER_CLICK));
            }
            REL_WHEEL => {
                self.ensure_pointer_emulating()?;
                self.pending_scroll.1 = self
                    .pending_scroll
                    .1
                    .saturating_add(value.saturating_mul(SCROLL_UNITS_PER_CLICK));
            }
            _ => {
                return Err(Error::InvalidArgument(format!(
                    "libei backend: unsupported REL axis {axis:#x}"
                )));
            }
        }
        Ok(())
    }

    fn emit_abs(&mut self, _axis: u16, _value: i32) -> Result<()> {
        Err(Error::InvalidArgument(
            "libei backend: absolute axes not yet supported (no subcommand requires them)"
                .into(),
        ))
    }

    fn sync(&mut self) -> Result<()> {
        if self.pending_rel != (0.0, 0.0) {
            if let Some(p) = self.pointer.as_ref() {
                p.motion_relative(self.pending_rel.0, self.pending_rel.1);
            }
            self.pending_rel = (0.0, 0.0);
        }
        if self.pending_scroll != (0, 0) {
            if let Some(s) = self.scroll.as_ref() {
                s.scroll_discrete(self.pending_scroll.0, self.pending_scroll.1);
            }
            self.pending_scroll = (0, 0);
        }

        let ts = now_us();
        let serial = self.connection.serial();
        if self.keyboard_emulating {
            let (_, dev) = self.keyboard.as_ref().unwrap();
            dev.device().frame(serial, ts);
        }
        if self.pointer_emulating {
            if let Some(dev) = self.pointer_device.as_ref() {
                dev.device().frame(serial, ts);
            }
        }
        self.connection
            .flush()
            .map_err(|e| Error::InvalidArgument(format!("libei flush: {e}")))?;
        Ok(())
    }
}

impl Drop for Libei {
    fn drop(&mut self) {
        let serial = self.connection.serial();
        if self.keyboard_emulating {
            if let Some((_, dev)) = self.keyboard.as_ref() {
                dev.device().stop_emulating(serial);
            }
        }
        if self.pointer_emulating {
            if let Some(dev) = self.pointer_device.as_ref() {
                dev.device().stop_emulating(serial);
            }
        }
        let _ = self.connection.flush();
    }
}

async fn portal_connect() -> Result<(PortalHold, OwnedFd)> {
    let proxy = RemoteDesktop::new().await.map_err(portal_err)?;
    let session = proxy.create_session().await.map_err(portal_err)?;

    // Pull any token persisted from a previous run so the portal can
    // skip the consent dialog. First run (or after the user revoked
    // via GNOME's privacy settings) returns None and prompts again.
    let existing_token = read_restore_token();
    proxy
        .select_devices(
            &session,
            DeviceType::Keyboard | DeviceType::Pointer,
            existing_token.as_deref(),
            PersistMode::ExplicitlyRevoked,
        )
        .await
        .map_err(portal_err)?;

    let request = proxy
        .start(&session, &WindowIdentifier::default())
        .await
        .map_err(portal_err)?;
    let selected = request.response().map_err(portal_err)?;

    // One-line diagnostic so users can see exactly what the portal
    // granted (in particular: did Pointer come through, or only
    // Keyboard?). Gated on `RDOTOOL_DEBUG` to avoid noise in normal
    // use; flip on if a command seems to silently no-op.
    if std::env::var_os("RDOTOOL_DEBUG").is_some() {
        eprintln!("rdotool: portal granted devices: {:?}", selected.devices());
    }

    // Persist whatever token the portal handed back. The portal may
    // rotate the token across runs, so always save the latest.
    if let Some(token) = selected.restore_token() {
        if let Err(e) = write_restore_token(token) {
            eprintln!(
                "rdotool: warning: failed to save portal restore token ({e}); \
                 you may be prompted again next run"
            );
        }
    }

    let fd: OwnedFd = proxy.connect_to_eis(&session).await.map_err(portal_err)?;
    Ok((
        PortalHold {
            _proxy: proxy,
            _session: session,
        },
        fd,
    ))
}

/// Where the portal restore token lives. Per XDG basedirs:
/// `$XDG_STATE_HOME/rdotool/restore-token`, falling back to
/// `$HOME/.local/state/rdotool/restore-token`.
fn restore_token_path() -> Option<PathBuf> {
    let base = if let Some(xdg) =
        std::env::var_os("XDG_STATE_HOME").filter(|s| !s.is_empty())
    {
        PathBuf::from(xdg)
    } else if let Some(home) = std::env::var_os("HOME").filter(|s| !s.is_empty()) {
        PathBuf::from(home).join(".local").join("state")
    } else {
        return None;
    };
    Some(base.join("rdotool").join("restore-token"))
}

fn read_restore_token() -> Option<String> {
    let path = restore_token_path()?;
    let raw = fs::read_to_string(&path).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

fn write_restore_token(token: &str) -> std::io::Result<()> {
    let Some(path) = restore_token_path() else {
        return Ok(()); // No HOME / XDG_STATE_HOME — silently skip.
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    // Atomic write: tmp file + rename. 0600 so other users can't
    // pick up a credential that maps to this user's portal consent.
    let tmp = path.with_extension("tmp");
    {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)?;
        f.write_all(token.as_bytes())?;
        f.sync_all()?;
    }
    fs::rename(&tmp, &path)?;
    Ok(())
}

struct Discovered {
    keyboard: Option<(ei::Keyboard, reis::event::Device)>,
    pointer: Option<ei::Pointer>,
    button: Option<ei::Button>,
    scroll: Option<ei::Scroll>,
    pointer_device: Option<reis::event::Device>,
}

fn wait_for_devices(
    connection: &Connection,
    iter: &mut EiConvertEventIterator,
) -> Result<Discovered> {
    let mut keyboard: Option<ei::Keyboard> = None;
    let mut keyboard_device: Option<reis::event::Device> = None;
    let mut pointer: Option<ei::Pointer> = None;
    let mut button: Option<ei::Button> = None;
    let mut scroll: Option<ei::Scroll> = None;
    let mut pointer_device: Option<reis::event::Device> = None;

    // Wait until we have a keyboard AND a pointer device. Mutter and
    // KWin grant both when we ask for Keyboard + Pointer + Button +
    // Scroll; if a future compositor only grants a subset, we'd hang
    // here. If that becomes a real problem, switch to a poll(2) loop
    // with a timeout instead of the blocking iterator.
    while keyboard_device.is_none() || pointer_device.is_none() {
        let event = iter
            .next()
            .ok_or_else(|| {
                Error::InvalidArgument(
                    "libei stream closed before keyboard + pointer devices appeared".into(),
                )
            })?
            .map_err(reis_err)?;

        match event {
            EiEvent::SeatAdded(s) => {
                s.seat.bind_capabilities(&[
                    DeviceCapability::Keyboard,
                    DeviceCapability::Pointer,
                    DeviceCapability::Button,
                    DeviceCapability::Scroll,
                ]);
                connection.flush().ok();
            }
            EiEvent::DeviceResumed(r) => {
                let d = r.device;
                if std::env::var_os("RDOTOOL_DEBUG").is_some() {
                    eprintln!(
                        "rdotool: libei device {:?} caps=[{}{}{}{}]",
                        d.name(),
                        if d.has_capability(DeviceCapability::Keyboard) { "kb " } else { "" },
                        if d.has_capability(DeviceCapability::Pointer) { "ptr " } else { "" },
                        if d.has_capability(DeviceCapability::Button) { "btn " } else { "" },
                        if d.has_capability(DeviceCapability::Scroll) { "scr " } else { "" },
                    );
                }
                if keyboard.is_none() {
                    if let Some(kb) = d.interface::<ei::Keyboard>() {
                        keyboard = Some(kb);
                        keyboard_device = Some(d.clone());
                    }
                }
                if pointer_device.is_none() {
                    if let Some(p) = d.interface::<ei::Pointer>() {
                        pointer = Some(p);
                        // Button + Scroll typically share the device
                        // that owns Pointer. Pull them now so they
                        // stay paired with `pointer_device`.
                        button = d.interface::<ei::Button>();
                        scroll = d.interface::<ei::Scroll>();
                        pointer_device = Some(d);
                    }
                }
            }
            EiEvent::Disconnected(d) => {
                return Err(Error::InvalidArgument(format!(
                    "libei disconnected during device discovery: {:?} {}",
                    d.reason, d.explanation
                )));
            }
            _ => {}
        }
    }

    Ok(Discovered {
        keyboard: keyboard.zip(keyboard_device),
        pointer,
        button,
        scroll,
        pointer_device,
    })
}

fn now_us() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_micros() as u64)
        .unwrap_or(0)
}

fn portal_err(e: ashpd::Error) -> Error {
    Error::InvalidArgument(format!("portal: {e}"))
}

fn reis_err(e: reis::Error) -> Error {
    Error::InvalidArgument(format!("libei: {e}"))
}
