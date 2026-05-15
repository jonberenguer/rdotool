# `rdotool click` — mouse button events

`rdotool click` emits mouse button events at the cursor's current
position. Each positional argument is a single hex byte that encodes
*which* button and *what edge* (press, release, both, or neither).

Use `rdotool click` when you need:

- **A single click** at the current cursor position.
- **A drag** — press a button, move the cursor, release the button.
- **Right- / middle- / side-button** clicks (not just left).
- **A repeated click** (double-click, treble-click, …).

## Synopsis

```
rdotool click [OPTIONS] <hex> [<hex>...]
```

## Encoding

Each positional argument is a single byte expressed as hex. The two
nibbles encode different things:

```
   high nibble       low nibble
        v                v
  0  x  C        0  ──── button index (0 = LEFT, 1 = RIGHT, ...)
        ^
   action bits  ──── 0x40 = press,  0x80 = release
                     0x40 | 0x80 = 0xC0 = press + release
                     0x00         = no event, just a delay
```

The `0x` prefix is optional; `c0` and `0xC0` are equivalent.

### Low nibble — button selector

| Low nibble | Button       | Symbol      | Typical use      |
| ---------: | ------------ | ----------- | ---------------- |
| `0`        | `BTN_LEFT`   | 0x110 / 272 | Primary click    |
| `1`        | `BTN_RIGHT`  | 0x111 / 273 | Context menu     |
| `2`        | `BTN_MIDDLE` | 0x112 / 274 | Wheel-button click / paste |
| `3`        | `BTN_SIDE`   | 0x113 / 275 | Browser "Back"   |
| `4`        | `BTN_EXTRA`  | 0x114 / 276 | Browser "Forward" |
| `5`        | `BTN_FORWARD`| 0x115 / 277 | (rarely used)    |
| `6`        | `BTN_BACK`   | 0x116 / 278 | (rarely used)    |
| `7`        | `BTN_TASK`   | 0x117 / 279 | (rarely used)    |

Internally the keycode is computed as `BTN_LEFT + (raw & 0xf)`.

### High nibble — edge selector

| High nibble | Effect                                       |
| ----------: | -------------------------------------------- |
| `0x00`      | No event. Just sleeps `--next-delay` ms.     |
| `0x40`      | Press only (button goes down, stays down).   |
| `0x80`      | Release only (button goes up).               |
| `0xC0`      | Press + release in sequence — a "full click". |

Other values in the high nibble are ignored — only bits `0x40` and
`0x80` are inspected.

### Common combined codes

| Hex   | Meaning                                |
| ----- | -------------------------------------- |
| `0xC0`| Left click (press + release)           |
| `0xC1`| Right click                            |
| `0xC2`| Middle click                           |
| `0xC3`| Side click                             |
| `0x40`| Press left, leave down (for drags)     |
| `0x80`| Release left (pairs with `0x40`)       |
| `0x41`| Press right (rare)                     |
| `0x00`| Just a delay (legacy "extra sleep")    |

## Options

| Flag                       | Default | Effect |
| -------------------------- | ------- | ------ |
| `-r`, `--repeat`           | `1`     | Repeat the whole button sequence this many times. Useful for double-click (`--repeat 2`). |
| `-D`, `--next-delay`       | `25`    | Milliseconds between events. A full click (`0xC0`) sleeps twice. |
| `-P`, `--press-release`    | off     | Force press + release on every button, ignoring the high-nibble action bits. Equivalent to "treat every code as `0xC0`". |

## Worked examples

```sh
# Single left click.
rdotool click 0xC0

# Right click (e.g. to open a context menu).
rdotool click 0xC1

# Middle click.
rdotool click 0xC2

# Double-click left.
rdotool click --repeat 2 0xC0

# Triple-click left (three clicks; in many editors selects the line).
rdotool click --repeat 3 0xC0

# Press-and-hold + release pair (separated by other commands):
rdotool click 0x40                    # press left
rdotool mousemove -x 100 -y 50        # drag
rdotool click 0x80                    # release left
# (Equivalent to a drag-select on most windows.)

# Sequence: click right (open menu) + wait + click left to choose:
rdotool click 0xC1 --next-delay 200 0xC0

# Click with a custom delay (slow click for rate-limited UIs):
rdotool click --next-delay 100 0xC0
```

## Where the click lands

This depends on which backend is bound to the socket.

### `rdotool-agent` (libei) — Wayland desktops

The libei sender holds its own logical "virtual pointer" position.
It starts at the user's cursor position when the agent comes up, and
moves by `motion_relative` deltas each time `rdotool mousemove`
fires. **Within a single agent session the position persists across
`rdotool` invocations**, so:

```sh
rdotool mousemove -x 100 -y 50       # cursor moves +100 +50
rdotool click 0xC0                   # clicks at the new spot
```

works as expected.

Important consequence: if you restart the agent, the virtual pointer
re-initialises to wherever the visible cursor currently is, *not* to
where you'd left it. You can always re-anchor with a small
`rdotool mousemove` before clicking if uncertain.

### `rdotoold` (uinput) — TTY / wlroots / X11

The uinput device contributes to the same logical cursor that the
physical mouse drives, so `rdotool click 0xC0` clicks at the visible
cursor position without needing a preceding motion. This is the
classic xdotool-like model.

## Drag-and-drop pattern

The cleanest drag uses three commands:

```sh
# 1. Move to the start point.
rdotool mousemove -x ... -y ...

# 2. Press the button and start emulating a held drag.
rdotool click 0x40

# 3. Move while the button is held.
rdotool mousemove -x ... -y ...

# 4. Release.
rdotool click 0x80
```

On the libei agent, the held-press state is part of the live
libei device session, so the press in step 2 is still "down" when
step 4 fires — as long as no other process clears it.

## Common gotchas

- **`0xC0` is "press + release"** — it's *not* a hex byte you copy
  from a screenshot of someone's else's terminal that meant
  something different. If you encounter a script written for the
  predecessor C tool with `0x40` / `0x80` combined into a single
  code, the meaning is the same.
- **The high nibble's `0x10`, `0x20`, `0x100`, etc. are not used.**
  Only `0x40` (press) and `0x80` (release) matter. `0xff` is
  effectively `0xC0` (press + release with junk bits ignored).
- **Repeats include the per-event delay.** `--repeat 2 0xC0` runs
  press / sleep / release / sleep / press / sleep / release / sleep,
  so the inter-click gap is at least `--next-delay`. Increase
  `--next-delay` for apps that debounce.
- **`0xC0` on a libei agent that just started** may click at the
  visible cursor position — but on some compositors the agent's
  initial virtual-pointer position is `(0, 0)` instead. Move first
  if unsure: `rdotool mousemove -x 0 -y 0` (zero-magnitude moves are
  not protocol-violating; they re-anchor the virtual cursor).
- **`-P` / `--press-release` ignores the high nibble.** Useful for
  scripts that want "click this button" without thinking about edges,
  but if you mix `0x40` and `0xC0` in the same call, `-P` turns
  both into a full click.

## See also

- [`rdotool mousemove`](commands.md#mousemove) — moves the cursor
  before / between clicks.
- [`rdotool key`](key.md) — for keyboard equivalents (e.g. Enter
  instead of click).
- [`backends.md`](backends.md) — how the click reaches the
  compositor differs between libei and uinput.
- [Linux input event codes header][iek] — authoritative list of
  `BTN_*` codes.

[iek]: https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/tree/include/uapi/linux/input-event-codes.h
