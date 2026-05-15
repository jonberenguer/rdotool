# Architecture

`rdotool` is split into three small binaries that communicate over
an `AF_UNIX SOCK_DGRAM` socket using the kernel's native
`input_event` wire format.

```
┌──────────┐        ┌─────────────────────────────────┐
│ rdotool  │        │  rdotool-agent  (Wayland)       │
│ (client) │ ─────► │    portal handshake → libei     │
└──────────┘        └─────────────────────────────────┘
     │                              │
     │   24-byte input_event over   │
     │   AF_UNIX SOCK_DGRAM         │
     │                              ▼
     │              Mutter / KWin compositor
     │
     │              ┌─────────────────────────────────┐
     └────────────► │  rdotoold  (TTY / wlroots / CI) │
                    │    write to /dev/uinput          │
                    └─────────────────────────────────┘
                                    │
                                    ▼
                              Linux kernel input layer
```

Both daemons accept the **same wire protocol**. The client doesn't
know or care which one answers.

## Wire protocol

A single 24-byte little-endian record per message — the same
`struct input_event` the kernel uses on `/dev/input/event*`:

```c
struct input_event {
    struct timeval time;   // 16 bytes (tv_sec, tv_usec)
    uint16_t       type;   //  2 bytes — EV_SYN | EV_KEY | EV_REL | EV_ABS
    uint16_t       code;   //  2 bytes — KEY_* / BTN_* / REL_* / ABS_* / SYN_REPORT
    int32_t        value;  //  4 bytes — state (key) or magnitude (axis)
};
```

`SOCK_DGRAM` means no framing — every message is exactly one
`input_event`. Short writes are not possible (kernel guarantees
all-or-nothing). The wire protocol is documented further in
`src/event.rs` and `src/socket.rs`.

## Selection model

Both daemons compete for the same socket path
(`$XDG_RUNTIME_DIR/.rdotool_socket` by default, overridable via
`$RDOTOOL_SOCKET` or `-p`). Only one can be bound at a time;
whichever is running is the one the client will talk to.

There is **no `--backend` flag on the client** — the choice happens
implicitly at the daemon level. To switch from uinput to libei or
back, stop one daemon and start the other.

## What each binary contains

### `rdotool` (the client)

- Argument parsing (`clap`) and dispatch.
- The five subcommand modules (`click`, `mousemove`, `type`, `key`,
  `stdin`).
- A thin `Backend` impl (`backend::Daemon`) that opens the Unix
  datagram socket and `send()`s an `input_event` for each emit.

No `libei`, no `tokio`, no `ashpd`. About 800 KB stripped.

### `rdotool-agent` (libei translator)

- Opens an `xdg-desktop-portal` `RemoteDesktop` session via
  `ashpd`.
- Calls `ConnectToEIS` and runs the libei sender handshake via
  `reis`.
- Binds keyboard + pointer capabilities on the seat; collects
  device handles for keyboard, pointer, button, scroll.
- Persists the portal's restore token to
  `$XDG_STATE_HOME/rdotool/restore-token` so subsequent starts skip
  the consent dialog.
- Binds the daemon socket and runs a recv loop that dispatches each
  `input_event` to the appropriate libei interface call:
  - `EV_KEY` → `Keyboard::key()` (or `Button::button()` for codes
    `≥ BTN_MISC`)
  - `EV_REL` → buffered into `pending_rel` / `pending_scroll`
  - `EV_ABS` → currently errors (no subcommand needs it)
  - `EV_SYN` → flush via `device.frame()`
- Drops `start_emulating` / `stop_emulating` brackets correctly.

About 3 MB stripped — most of the size is the `zbus` / `tokio`
stack.

### `rdotoold` (uinput translator)

- Opens `/dev/uinput` with the standard ioctls (`UI_SET_EVBIT`,
  `UI_SET_KEYBIT`, …) to register a virtual device with keyboard +
  mouse capabilities.
- Binds the daemon socket and writes each received `input_event`
  straight through to `/dev/uinput`.
- Enforces an event-type whitelist (`EV_SYN | EV_KEY | EV_REL |
  EV_ABS`) — same as the agent, intentionally duplicated for
  defense in depth.

About 700 KB stripped. No async, no libei.

## Why two daemons

The user-facing reason: GNOME and KDE on Wayland filter synthetic
input from `BUS_VIRTUAL` uinput devices, so uinput events show up
in `evtest` but don't reach applications. libei via the portal is
the supported path on those compositors. wlroots compositors (Sway,
Hyprland) and TTYs don't filter and uinput works directly.

The architectural reason: keeping the client unchanged (same
subcommands, same wire protocol) means scripts written for one
backend keep working when you switch to the other. The daemons
isolate their respective stacks — `rdotool-agent` carries the libei
+ portal + async-runtime dependencies; `rdotoold` carries only
`nix`/`libc`. Users who only need TTY automation can build with
`--no-default-features --features uinput-daemon` and avoid every
gram of the libei stack.

## Why the agent persists state

Each `rdotool` invocation is a fresh process. If the libei session
were opened per-invocation, the libei virtual pointer would reset
its logical position to `(0, 0)` every time, so `rdotool mousemove
... && rdotool click` would always click at the origin. Holding the
libei session in a long-lived agent keeps the virtual pointer's
position alive between invocations.

The same reason explains why the agent does the portal consent at
startup, not per-call: the dbus / zbus connection that owns the
portal session must outlive the libei socket. The agent's tokio
runtime is kept alive for the whole session for this reason; it's
never re-entered after setup.

## Cargo features

| Feature          | Default | What it gates                          |
| ---------------- | ------- | -------------------------------------- |
| `libei-agent`    | on      | `rdotool-agent` binary; `ashpd`, `reis`, `tokio` deps; `src/backend/libei.rs`. |
| `uinput-daemon`  | off     | `rdotoold` binary; defense-in-depth event-type whitelist test. |

`rdotool` (the client) takes no feature flags. It's always built.

## Source layout

```
src/
├── lib.rs                — module decls, Error/Result types
├── event.rs              — InputEvent struct, EV_*/SYN/REL/ABS constants
├── keycodes.rs           — KEY_*/BTN_* numeric constants
├── keymap.rs             — ASCII → KeyDef tables
├── socket.rs             — path resolution, send_event() helper
├── uinput.rs             — /dev/uinput ioctl wrappers (used only by rdotoold)
├── backend/
│   ├── mod.rs            — `Backend` trait
│   ├── daemon.rs         — `Daemon` impl: SOCK_DGRAM emitter (used by rdotool)
│   └── libei.rs          — `Libei` impl: portal + libei (used by rdotool-agent)
├── commands/
│   ├── click.rs          — `rdotool click`
│   ├── mousemove.rs      — `rdotool mousemove`
│   ├── type_cmd.rs       — `rdotool type`
│   ├── key.rs            — `rdotool key`
│   └── stdin_cmd.rs      — `rdotool stdin`
└── bin/
    ├── rdotool.rs        — client entry point
    ├── rdotoold.rs       — uinput daemon
    └── rdotool_agent.rs  — libei agent
```

## See also

- [`commands.md`](commands.md) — what each subcommand does.
- [`backends.md`](backends.md) — practical "which daemon do I want"
  guidance.
- [`security.md`](security.md) — trust model.
- [`../WAYLAND.md`](../WAYLAND.md) — design history of the libei
  redesign (Phases 1–6).
- [`../NOTES.md`](../NOTES.md) — running state and security audit
  notes.
