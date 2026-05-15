# CLAUDE.md — rdotool

Rust input-automation tool. Two binaries from one crate: `rdotool` (CLI
client) and `rdotoold` (daemon that owns `/dev/uinput`). The daemon listens
on an `AF_UNIX` `SOCK_DGRAM` socket and writes incoming `struct input_event`
records to the kernel verbatim.

**Before doing anything else, read `NOTES.md`** in this directory. It is
the portable record of prior conversation state: build status, decisions
made, friction points expected on first build, and the security findings
that drove design choices. Update it as state changes.

## Hard constraints

- **Wire format is fixed.** A 24-byte little-endian `input_event` (16-byte
  `timeval` + `u16 type` + `u16 code` + `i32 value`) is the protocol. Do not
  add framing, headers, or length prefixes — the kernel uinput interface
  expects this exact layout.
- **Daemon must not relay event types it didn't register for.** The
  `is_event_type_allowed` whitelist in `src/bin/rdotoold.rs` is a deliberate
  defense-in-depth check, not vestigial. Keep it.
- **No new top-level dependencies without discussion.** The crate's
  *required* deps are `clap`, `nix`, `libc`, `thiserror`. The
  `libei-agent` feature additionally pulls `ashpd`, `reis`, and
  `tokio` (with their transitives — zbus, wayland-client, etc.) —
  these are gated behind the feature so that `--no-default-features
  --features uinput-daemon` keeps the original tiny-auditable shape.
  Adding a uinput / evdev crate, or pulling another async runtime, or
  bringing in a third Wayland-input library would defeat the
  "tiny, auditable" reason the port exists. The justification for
  the libei stack is recorded in `NOTES.md`; new deps need the same.

## Design invariants (do not revert)

These are deliberate choices grounded in a prior security audit. Don't
"clean them up" or refactor them back to a more obvious form:

- `keymap.rs` indexes the ASCII map by `u8`, not signed `char`. A
  signed-index lookup on a 128-entry table is a real OOB read for any
  byte ≥ 0x80 — every UTF-8 continuation byte triggers it.
- `rdotoold` does **not** exec `xinput` when `$DISPLAY` is set. A
  prior implementation did, `vfork`+`execl`-ing `/usr/bin/xinput` as
  root with the invoking user's X environment inherited. Don't add it
  back.
- `stdin_cmd.rs` restores the terminal from `SIGINT`, `SIGTERM`, and
  `SIGHUP`, and uses `libc::_exit` from the handler (async-signal-safe).
  Don't switch to `std::process::exit` — it runs atexit handlers from
  a signal context.
- `commands/click.rs` derives the button keycode as
  `BTN_LEFT + (raw & 0xf)`, *not* `BTN_MISC | (raw & 0xf)`. The
  earlier `BTN_MISC` form emitted `BTN_0..BTN_F` (0x100..0x10f),
  which compositors and apps don't treat as mouse-button events.
- The libei backend coalesces `motion_relative` / `scroll` /
  `scroll_discrete` into `pending_rel` / `pending_scroll`, flushed in
  `sync()`. libei treats more than one of those per `ei_device.frame`
  as a protocol violation that may disconnect the client. Don't
  split the buffers back into per-call emits.
- Both daemons keep their own event-type whitelist
  (`is_event_type_allowed` in `rdotoold`, the `match` in
  `rdotool_agent::dispatch`). Each daemon owns its filter — defense
  in depth. Don't centralise into a single shared check that one of
  them might drift out of.

## Module layout

```
src/
├── lib.rs                — module decls, Error/Result types
├── event.rs              — InputEvent struct, EV_*/SYN/REL/ABS constants
├── keycodes.rs           — KEY_*/BTN_* numeric constants
├── keymap.rs             — ASCII → KeyDef tables (with unit tests)
├── socket.rs             — path resolution, emit()/send_event() helpers
├── uinput.rs             — /dev/uinput ioctl wrappers, device setup
├── commands/
│   ├── click.rs          — `rdotool click`
│   ├── mousemove.rs      — `rdotool mousemove`
│   ├── type_cmd.rs       — `rdotool type` (renamed: `type` is reserved)
│   ├── key.rs            — `rdotool key`
│   └── stdin_cmd.rs      — `rdotool stdin` (raw terminal mode)
└── bin/
    ├── rdotool.rs        — client entry point (clap dispatcher)
    └── rdotoold.rs       — daemon entry point (uinput + recv loop)
```

`commands/mod.rs` re-exports the five subcommand modules; each exposes a
clap-derive `*Args` struct and a `run(&UnixDatagram, *Args) -> Result<()>`.

## Build / test workflow

- **Runtime testing happens on a separate Linux host.** `/dev/uinput`
  may not be available on the dev machine.
- The expected build path is Docker BuildKit with `--output=build`:
  ```
  docker buildx build --output=type=local,dest=build .
  ```
  Result: `build/rdotool` and `build/rdotoold` materialised on the host.
  This has been verified once — see `NOTES.md` for the resolved
  toolchain version and fixes applied.
- Native `cargo build --release --bins` also works if a toolchain is
  available — artifacts land under `target/release/`.
- Tests are layered: see `TESTING.md` for the smoke / unit / e2e split.
  Unit tests (`cargo test --lib`) run anywhere with a Rust 1.85+
  toolchain; everything else needs the target host.

## Coding conventions specific to this project

- `nix` API drifts across versions; the crate is pinned to `0.29`. Termios
  is intentionally *not* routed through nix — `Termios` wraps a `RefCell`
  and is `!Sync`, so `stdin_cmd.rs` uses `libc::tcgetattr` /
  `libc::tcsetattr` directly and stashes a `libc::termios` copy in a
  `OnceLock`. Re-check that path before bumping nix.
- All inline `unsafe` blocks need a `SAFETY:` comment naming the
  invariant. The existing ones are minimal and intentional — prefer using
  `std::os::unix::net::UnixDatagram` over raw socket syscalls.
- Comments should explain *why*, not *what*. Existing comments call out
  non-obvious things (the absolute-mousemove `INT32_MIN` teleport trick,
  the click flag encoding, the OOB-bug fix). Don't add comments that
  restate code.
- The `Error` enum is in `src/lib.rs`. Add new variants there; do not
  introduce per-module error types.

## Wire protocol summary

Client `connect()`s a `SOCK_DGRAM` `AF_UNIX` socket to the daemon's bound
path and `write()`s 24-byte `InputEvent` records. Daemon `recv()`s 24
bytes at a time and `write()`s them to the uinput fd, gated by an
event-type whitelist (`is_event_type_allowed`).
