# Choosing a backend

`rdotool` can drive input through one of two daemons. They speak the
same wire protocol; the client is identical in both deployments.
This page covers how to pick the right one and what to do when
something doesn't work.

## Decision matrix

| Environment                            | Use            | Why |
| -------------------------------------- | -------------- | --- |
| GNOME on Wayland                       | `rdotool-agent` | Mutter filters synthetic uinput events; libei via the portal is the supported path. |
| KDE Plasma on Wayland                  | `rdotool-agent` | KWin filters `BUS_VIRTUAL` uinput devices for the same reason. |
| Sway / Hyprland (wlroots compositors)  | either          | wlroots accepts uinput. libei works too if `xdg-desktop-portal` is configured. |
| GNOME / KDE on X11                     | `rdotoold`      | X11 doesn't filter synthetic inputs. libei is overkill. |
| TTY                                    | `rdotoold`      | libei requires a portal which requires a session. |
| Headless / CI                          | `rdotoold`      | Same — no portal in a session-less env. |

## How selection happens

Both daemons bind the same socket path (`$XDG_RUNTIME_DIR/.rdotool_socket`
by default; `$RDOTOOL_SOCKET` overrides). Only one can be bound at
any moment. The `rdotool` client doesn't pick — it just talks to
whatever is bound.

To switch backends:

```sh
# Stop the current daemon, then start the other.
systemctl --user stop rdotool-agent.service
sudo rdotoold &
# … later, the reverse:
sudo pkill rdotoold
systemctl --user start rdotool-agent.service
```

## libei (`rdotool-agent`) — practical notes

### Strengths

- Reaches GNOME / KDE Wayland sessions where uinput is filtered.
- No root or `/dev/uinput` access needed; runs as the logged-in
  user.
- Consent is per-user, per-machine: one dialog at install time, then
  silent.

### Limitations

- `mousemove --absolute` currently errors (would need the libei
  `PointerAbsolute` capability; not yet wired up).
- The libei "virtual pointer" has its own logical position. It
  starts wherever the visible cursor is when the agent boots, then
  tracks `mousemove` deltas. **Within the agent's lifetime, the
  position persists across `rdotool` invocations** (this is on
  purpose — see [`architecture.md`](architecture.md)). If you
  restart the agent, the next `click` may land somewhere different
  from where you'd expect; re-anchor with `mousemove` if uncertain.
- Long-lived agents on machines where the libei ping interval
  exceeds the agent's drain frequency could theoretically time out
  the session. Not seen in practice; if it happens, restart the
  service.

### Troubleshooting

**No consent dialog appears.**

```sh
systemctl --user status xdg-desktop-portal
systemctl --user status xdg-desktop-portal-gnome    # or -kde
```

If those aren't running, the portal can't open the dialog. Install
the matching `xdg-desktop-portal-*` package for your desktop.

**Dialog appears every time.**

The restore token isn't being saved. Check:

```sh
ls -la ~/.local/state/rdotool/restore-token
# Expected: -rw------- ... a file with a long opaque string.
```

If the file is missing, the agent's write step failed —
`journalctl --user -u rdotool-agent` should show a warning. Common
causes: `$XDG_STATE_HOME` set to a non-existent or read-only path,
disk full.

**`click` doesn't seem to do anything.**

Run with `RDOTOOL_DEBUG=1` to see what devices the portal granted:

```sh
systemctl --user stop rdotool-agent
RDOTOOL_DEBUG=1 ~/.local/bin/rdotool-agent
# Expected output includes:
#   rdotool: portal granted devices: BitFlags<DeviceType>(0b11, Keyboard | Pointer)
#   rdotool: libei device "rdotool virtual pointer" caps=[ptr btn scr ]
#   rdotool: libei device "rdotool virtual keyboard" caps=[kb ]
```

If `Pointer` is missing from the granted devices, the consent dialog
didn't grant pointer access — re-run the install path with attention
to the dialog's *Allow Remote Interactions* toggle.

**Cursor doesn't visibly move when using GNOME Remote Desktop or a
VNC viewer.**

GNOME Remote Desktop's RDP/VNC frontend can leave a stale cursor
position visible client-side even when the server-side cursor has
moved. The libei events are reaching Mutter regardless. Verify
with a side-effect test: focus an editor, run
`rdotool click 0xC0` while the cursor is hovering over it (the
agent should reflect this), then `rdotool type "x"` and see if `x`
arrives in the editor.

## uinput (`rdotoold`) — practical notes

### Strengths

- Same model as `xdotool` on X11: clicks land at the visible cursor
  position because the uinput device merges with the physical mouse.
- No portal, no consent dialog.
- Works on TTYs and headless CI where there's no compositor.

### Limitations

- Default GNOME / KDE Wayland sessions filter the events. `evtest`
  shows them, applications don't see them.
- Needs `/dev/uinput` write access — root or the `input` group with
  a udev rule.

### Troubleshooting

**`failed to open /dev/uinput: Permission denied`**

You don't have write access. Use root, or set up the `input`-group
udev rule from [`installation.md`](installation.md#b-udev-rule--input-group-recommended).

**Daemon prints `/tmp/.rdotool_socket` instead of
`/run/user/<uid>/...`.**

`sudo` stripped `XDG_RUNTIME_DIR`. Either preserve it:

```sh
sudo --preserve-env=XDG_RUNTIME_DIR ./rdotoold &
```

or pin both sides to an explicit path:

```sh
sudo ./rdotoold -p /tmp/.rdotool_socket &
export RDOTOOL_SOCKET=/tmp/.rdotool_socket
```

**`evtest` sees the events but the focused window doesn't react.**

The compositor is filtering. You're on default GNOME or KDE Wayland;
switch to the libei agent (`rdotool-agent`).

**Stale socket after `rdotoold` exits with `kill -9`.**

The graceful-shutdown path didn't run. Remove manually:

```sh
rm $XDG_RUNTIME_DIR/.rdotool_socket
```

`rdotoold` and `rdotool-agent` both detect and remove a stale socket
on startup, so this only blocks you if you don't restart the daemon
between manual `rm`s.

## Generic "daemon not reachable"

```
rdotool: daemon not reachable at `/run/user/1000/.rdotool_socket`: …
rdotool: is rdotoold running? expected socket at /run/user/1000/.rdotool_socket
rdotool: start `rdotool-agent` (Wayland desktop) or `rdotoold` (uinput) first.
```

You don't have a daemon bound. Check:

```sh
systemctl --user status rdotool-agent
# or:
pgrep -a rdotoold
ls -la $XDG_RUNTIME_DIR/.rdotool_socket
```

`SOCK_DGRAM` is connection-less — `rdotool` checks the socket
exists at start-up but doesn't get a notification if the daemon
exits later. If commands start succeeding silently with no visible
effect, the daemon may have crashed; restart it.
