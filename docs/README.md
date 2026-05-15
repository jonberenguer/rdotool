# rdotool documentation

`rdotool` is a Linux command-line input automation tool — type
strings, press keys, move the cursor, click mouse buttons, scroll
the wheel — from a script or terminal. It works on default GNOME /
KDE Wayland sessions (via `libei` + the XDG `RemoteDesktop` portal)
*and* on TTYs / Sway / Hyprland / headless CI (via `/dev/uinput`).

```
┌──────────┐   AF_UNIX SOCK_DGRAM (24-byte input_event)
│ rdotool  │ ───────────────────────────────────────┐
│ (client) │                                        │
└──────────┘                                        │
                                                    ▼
                        ┌──────────────────────────────┐
                        │ rdotool-agent (Wayland)      │
                        │   libei via XDG portal       │
                        │   ── or ──                   │
                        │ rdotoold (TTY / wlroots)     │
                        │   /dev/uinput                │
                        └──────────────────────────────┘
                                                    │
                                                    ▼
                                       Mutter / KWin / kernel
```

The client is the same in both deployments — it doesn't know or
care which daemon answers its socket.

## Quick start

```sh
# Wayland desktop (default — GNOME, KDE):
systemctl --user start rdotool-agent.service
rdotool type "hello, world!"

# TTY / wlroots:
sudo rdotoold &
rdotool type "hello, world!"
```

## Contents

| Topic                  | Where                              |
| ---------------------- | ---------------------------------- |
| Build and install      | [installation.md](installation.md) |
| Architecture overview  | [architecture.md](architecture.md) |
| All subcommands at a glance | [commands.md](commands.md)    |
| Deep dive — `rdotool key`   | [key.md](key.md)              |
| Deep dive — `rdotool click` | [click.md](click.md)          |
| Choosing a backend / troubleshooting | [backends.md](backends.md) |
| Security and trust model | [security.md](security.md)       |
| Manual pages (`man ...`) | [manpage/](manpage/)             |

For design rationale and the redesign history that landed the
current architecture, see the top-level [`WAYLAND.md`](../WAYLAND.md)
and [`NOTES.md`](../NOTES.md) — those are intentionally
implementation-flavoured and complement (rather than replace) the
user-facing docs here.

## Reporting issues

Bug reports welcome. Useful information to include:

- Output of `rdotool --version` and the daemon's `--version`.
- Distro, kernel version, compositor.
- Whether the issue reproduces with `RDOTOOL_DEBUG=1` set on the
  agent (extra diagnostics in `journalctl --user -u
  rdotool-agent`).

## License

AGPL-3.0-or-later.
