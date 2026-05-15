# Installation

`rdotool` ships as three small binaries:

| Binary           | Role                                |
| ---------------- | ----------------------------------- |
| `rdotool`        | The client. Always installed.       |
| `rdotool-agent`  | libei translator for Wayland desktops (GNOME / KDE). |
| `rdotoold`       | uinput translator for TTYs / wlroots compositors / CI. |

Install both daemons if you want flexibility; you only need one
running at any given moment.

## Building from source

### Docker (recommended)

```sh
docker buildx build --output=type=local,dest=build .
```

Produces `build/rdotool`, `build/rdotool-agent`, `build/rdotoold`.
The Docker build uses `--locked` so it fails loud if `Cargo.lock`
would need to change — refresh with `cargo generate-lockfile` (via
docker if no native toolchain) when intentionally taking new
dependency versions.

### Native cargo

```sh
# All three binaries:
cargo build --release --bins --features uinput-daemon

# Default (client + agent only, smallest install for Wayland users):
cargo build --release --bins

# Minimal uinput build (no libei deps at all):
cargo build --release --bins --no-default-features --features uinput-daemon
```

Native build requires Rust 1.86 or newer.

## Installing — Wayland desktop

This is the path for GNOME and KDE Plasma. The agent runs as the
logged-in user and uses the XDG `RemoteDesktop` portal.

### Per-user with systemd (recommended)

```sh
# 1. Place binaries on PATH.
mkdir -p ~/.local/bin
install -m 0755 build/rdotool build/rdotool-agent ~/.local/bin/

# 2. Install the systemd user unit shipped with the source.
mkdir -p ~/.config/systemd/user
install -m 0644 packaging/systemd/rdotool-agent.service \
                ~/.config/systemd/user/

# 3. Reload and enable.
systemctl --user daemon-reload
systemctl --user enable --now rdotool-agent.service

# 4. Verify.
systemctl --user status rdotool-agent.service
# Expect: Active: active (running) — and a journal line "READY".
```

### Per-user with XDG autostart (no systemd)

For distros without `systemd --user`:

```sh
mkdir -p ~/.local/bin ~/.config/autostart
install -m 0755 build/rdotool build/rdotool-agent ~/.local/bin/
install -m 0644 packaging/xdg/rdotool-agent.desktop \
                ~/.config/autostart/
```

Log out and log back in; the agent autostarts.

### First-run consent

The first time the agent connects to the portal it pops a system
dialog (`xdg-desktop-portal-gnome` or `-kde`):

> Allow Remote Interactions — rdotool wants to control inputs to
> this session.

Tick **Remember this selection** and click **Share**. The portal
returns a restore token that the agent writes to
`$XDG_STATE_HOME/rdotool/restore-token` (0600). Subsequent agent
starts read that token and skip the dialog.

To force a re-prompt later (e.g. for testing):

```sh
rm ~/.local/state/rdotool/restore-token
systemctl --user restart rdotool-agent.service
```

To revoke entirely, use GNOME Settings → Apps → (rdotool) → remove
permission.

## Installing — TTY / wlroots / headless

This is the path for Sway, Hyprland, TTYs, headless CI, or any
non-default-Wayland environment.

### Prerequisite — `/dev/uinput` access

```sh
ls -l /dev/uinput
# crw------- 1 root root 10, 223 ...
```

Pick one of:

#### A. Run as root (single session)

Simple but heavyweight:

```sh
sudo ./rdotoold &
```

If `sudo` strips `XDG_RUNTIME_DIR` (it does by default), the daemon
falls back to `/tmp/.rdotool_socket` while the client keeps looking
in `$XDG_RUNTIME_DIR`. Either:

```sh
sudo --preserve-env=XDG_RUNTIME_DIR ./rdotoold &
# or:
sudo ./rdotoold -p /tmp/.rdotool_socket &
export RDOTOOL_SOCKET=/tmp/.rdotool_socket
```

#### B. udev rule + `input` group (recommended)

Persistent, lets you run unprivileged:

```sh
sudo groupadd -f input
sudo usermod -aG input "$USER"

echo 'KERNEL=="uinput", GROUP="input", MODE="0660"' | \
  sudo tee /etc/udev/rules.d/99-uinput.rules

sudo udevadm control --reload-rules
sudo udevadm trigger
# Log out and back in so the group takes effect, then:
./rdotoold &
```

### No shipped systemd unit for `rdotoold`

`rdotoold` typically runs ad-hoc (CI script, one-shot terminal) or
as a distro-specific system service. There's no upstream unit
because the right shape depends on whether your distro wants it as a
system service, a user service, or a session-bound script.

## Installing the man pages

Shipped under `docs/manpage/` — `rdotool.1`, `rdotool-agent.1`, and
`rdotoold.8`. Per-user install (`man rdotool` etc. without root):

```sh
mkdir -p ~/.local/share/man/man1 ~/.local/share/man/man8
install -m 0644 docs/manpage/rdotool.1       ~/.local/share/man/man1/
install -m 0644 docs/manpage/rdotool-agent.1 ~/.local/share/man/man1/
install -m 0644 docs/manpage/rdotoold.8      ~/.local/share/man/man8/
# Rebuild man's cache (some distros do this automatically):
mandb ~/.local/share/man 2>/dev/null || true
```

System-wide (root):

```sh
sudo install -m 0644 docs/manpage/rdotool.1       /usr/local/share/man/man1/
sudo install -m 0644 docs/manpage/rdotool-agent.1 /usr/local/share/man/man1/
sudo install -m 0644 docs/manpage/rdotoold.8      /usr/local/share/man/man8/
sudo mandb
```

Then `man rdotool`, `man rdotool-agent`, `man rdotoold` work as
usual. Render-check before install with `groff -man -Tutf8
docs/manpage/rdotool.1 | less`.

## Verifying the install

```sh
rdotool --version              # rdotool 0.1.0
rdotool-agent --version        # rdotool-agent 0.1.0   (if installed)
rdotoold --version             # rdotoold 0.1.0        (if installed)
```

Then run any one of:

```sh
# Wayland agent path:
rdotool type "install verified"

# uinput daemon path:
sudo evtest        # pick "rdotoold virtual device"
# In another shell:
rdotool type "install verified"
```

If `type` lands in the focused window, you're done. See
[`backends.md`](backends.md) if not.

## Uninstall

```sh
systemctl --user disable --now rdotool-agent.service
rm ~/.config/systemd/user/rdotool-agent.service
rm ~/.config/autostart/rdotool-agent.desktop 2>/dev/null
rm ~/.local/bin/rdotool ~/.local/bin/rdotool-agent ~/.local/bin/rdotoold
rm -r ~/.local/state/rdotool                              # restore token
systemctl --user daemon-reload
```

For the uinput path, also remove `/etc/udev/rules.d/99-uinput.rules`
and your user from the `input` group if you set them up.
