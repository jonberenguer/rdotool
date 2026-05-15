# Security and trust model

`rdotool` lets one process synthesise input events into the user's
graphical session. That's a powerful capability — anything with
access to the daemon socket can type, click, scroll, or send key
combinations as if the user were sitting at the keyboard.

This page lays out who can do what, and how each piece of the
deployment limits the blast radius. It complements
[`../NOTES.md`](../NOTES.md), which has the implementation-flavoured
audit history.

## Trust boundaries

```
            Threat                          Mitigation
            ──────                          ──────────
  Local user A drives           Filesystem permissions: socket is
  user B's input session        0600, owned by the daemon's user.
                                Other users cannot connect.

  Compromised app in your       (libei path) Portal consent dialog
  session emits input via       at first agent start. The agent itself
  the agent                     must be running before any client can
                                use it; starting the agent triggers UI.

                                (uinput path) `rdotoold` requires write
                                access to /dev/uinput — typically only
                                root or members of the `input` group.

  Malicious daemon binary       Filesystem permissions on the binary
  spoofs rdotool[d|-agent]      itself; no different from any other
                                tool. Install from a trusted source.

  Persistence of consent        Restore token at
  is misused by an attacker     `$XDG_STATE_HOME/rdotool/restore-token`
  who can read your files       (0600). Anyone who can read your
                                $HOME has access to your input session
                                anyway — this isn't new attack surface.
```

## The libei path (rdotool-agent)

### What the portal consent grants

When you click **Share** on the first-run `xdg-desktop-portal` dialog
("Allow Remote Interactions"), you authorise the calling process —
the `rdotool-agent` binary — to open a libei sender connection. That
connection lets the agent push synthetic input events into your
GNOME / KDE session for the lifetime of the libei socket.

Things the consent **does** grant:

- The agent can emit keyboard, pointer, button, and scroll events at
  any time while it's running.
- Anyone with access to the agent's socket (filesystem-gated to your
  user, 0600) can drive that input through the agent.

Things the consent **does not** grant:

- It is not screencast. The agent does not request `SelectSources`,
  so the compositor does not stream video to the agent. (If a future
  change adds screen-capture or position queries, the consent
  surface grows — that's a decision to revisit.)
- It is not network-visible. The libei socket is a local Unix
  socket; the portal does not bridge it to any RDP / VNC peer.

### Restore token

The portal returns a `restore_token` after the consent grant; the
agent persists it to:

```
$XDG_STATE_HOME/rdotool/restore-token
# default: ~/.local/state/rdotool/restore-token
# permissions: 0600
# write: atomic via tmp + rename
```

The token is functionally a credential — possession of it (plus the
right calling-process identity) lets the agent re-establish the
libei session at any time **without** re-prompting the user. Anyone
who can read your `$XDG_STATE_HOME` already has full control of your
session (file ownership, shell access, etc.), so storing the token
under per-user 0600 perms doesn't introduce new attack surface — but
it's still a sensitive file. Don't email it, paste it into bug
reports, or commit it to a repo.

To revoke the token:

```sh
# Soft revoke — agent will re-prompt on next start.
rm ~/.local/state/rdotool/restore-token

# Hard revoke — also removes the portal's server-side memory:
# GNOME Settings → Apps → (rdotool) → remove permission
# or, KDE: System Settings → Apps → Permissions → ...
```

### Privilege level

`rdotool-agent` runs **as the logged-in user**, not root. It needs:

- Access to the session bus (dbus user instance) to talk to the
  portal — automatic.
- Read/write to `$XDG_STATE_HOME/rdotool/` for the restore token.
- Bind permission on `$XDG_RUNTIME_DIR/.rdotool_socket`.

Nothing in this path requires elevated privilege. This is a strong
improvement over the original C tool's design, which `vfork`+
`execl`'d `xinput` as root inheriting the invoking user's
`$DISPLAY` and `$XAUTHORITY`. That codepath is **deliberately not
ported** and must not be re-introduced — see `CLAUDE.md`.

## The uinput path (rdotoold)

### What `/dev/uinput` access grants

Anyone who can write to `/dev/uinput` can register a synthetic input
device and inject any keyboard / mouse / touchscreen event the kernel
recognises. By default this is root-only; the `input` group + udev
rule pattern in [`installation.md`](installation.md) makes it
delegable to specific users.

`rdotoold` runs with that access. The daemon:

- Registers exactly one virtual device with keyboard + mouse + (if
  enabled) touchscreen capabilities.
- Forwards `EV_SYN | EV_KEY | EV_REL | EV_ABS` events from its
  socket to `/dev/uinput`. Other event types are dropped — see
  "defense in depth" below.

The daemon **does not** exec anything during operation. There is no
fork-and-call-xinput codepath.

### Defense in depth: event-type whitelists

Both `rdotoold` and `rdotool-agent` independently filter incoming
events to the allowed type list:

```rust
EV_SYN | EV_KEY | EV_REL | EV_ABS
```

This duplication is intentional. Each daemon owns the filter at the
point it receives bytes from the client. Centralising the check in a
shared helper would re-introduce a "miss it once, miss it
everywhere" failure mode — if a future refactor accidentally bypassed
the helper, both daemons would forward unfiltered events. With two
copies, a regression in one daemon doesn't compromise the other.

## Open / accepted gaps

These are documented limitations, not bugs — items where a stronger
design exists but the cost wasn't worth paying yet. Tracked in
`NOTES.md`.

- **No `SO_PEERCRED` check on the daemon socket.** Filesystem
  permissions (0600 by default) are the only gate. Adding peer-cred
  verification would let the daemon reject connections from a UID
  other than its own, even if the socket file's permissions had been
  loosened. Worthwhile follow-up; not currently exploitable in the
  default deployment.
- **TOCTOU on stale-socket cleanup.** The daemons detect and remove
  a stale socket at startup; between the existence check and the
  removal, an adversary with write access to the directory could
  swap the file. Acceptable under `$XDG_RUNTIME_DIR/` (per-user,
  not writable by other users); risky if you run with
  `--socket-path /tmp/...`. Avoid `/tmp/` for socket paths in any
  multi-user context.
- **The agent does not drop privileges.** It runs as the invoking
  user throughout. Since it never needed root in the first place,
  there's nothing meaningful to drop.

## Reporting security issues

If you find a way to drive input into a session without going
through the daemon socket / portal consent, or to escalate from
"daemon socket access" to "shell as the daemon's user," that's a
security bug — please report it privately to the maintainers before
opening a public issue.
