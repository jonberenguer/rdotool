# `rdotool key` — raw keycode events

`rdotool key` is the lowest-level keyboard subcommand: it emits
`EV_KEY` events for a sequence of keycodes you specify by number,
each tagged with a press / release state. Unlike `rdotool type`,
nothing is decoded for you — no ASCII translation, no automatic
shift for capital letters, no keyboard-layout awareness. The codes
go on the wire as-is.

Use `rdotool key` when you need:

- **Modifier combinations** — Ctrl+L, Alt+Tab, Super+A, Ctrl+Alt+F4.
- **Non-typing keys** — Escape, Tab, F-keys, arrows, Home/End,
  PageUp/Down, Insert/Delete, Backspace, media keys.
- **Held keys** — press now, release later, with arbitrary other
  events in between.
- **Custom layouts** — for any keyboard layout, the keycode is the
  same; the compositor applies the layout when translating to a
  character.

## Synopsis

```
rdotool key [OPTIONS] <code:state> [<code:state>...]
```

## Argument syntax

Each positional argument is `<code>:<state>`:

- **`code`** — a Linux input keycode. Decimal by default, hex if
  prefixed `0x` / `0X`.
- **`state`** — `1` to press, `0` to release. (The Linux kernel
  also defines `2` for autorepeat; `rdotool key` will pass it
  through but no subcommand emits it on its own.)

A bare token with no colon is accepted as a fallback: the last
character is interpreted as the state (`0` → release, anything else
→ press) and everything before is the code. This is rarely what you
want; prefer the explicit `code:state` form.

## Options

| Flag                  | Default | Effect |
| --------------------- | ------- | ------ |
| `-d`, `--key-delay`   | `12`    | Milliseconds to sleep between consecutive events. |

## Common workflows

Most modifier-key combinations follow the same shape:

```
press modifier → press key → release key → release modifier
```

In `rdotool key` terms:

```sh
rdotool key 29:1 38:1 38:0 29:0       # Ctrl+L (refresh in many apps)
```

The order matters. Releasing the modifier before the key release
will not produce the combination — applications check for the
modifier state at the moment the key event arrives.

For a single non-modifier key, you still need both the press and
the release:

```sh
rdotool key 105:1 105:0               # Left arrow
rdotool key 28:1 28:0                 # Enter
```

Hex form, equivalent:

```sh
rdotool key 0x69:1 0x69:0             # Left arrow (105 = 0x69)
```

## Worked examples

### Single keys

```sh
rdotool key   1:1   1:0               # Escape
rdotool key  15:1  15:0               # Tab
rdotool key  28:1  28:0               # Enter
rdotool key  14:1  14:0               # Backspace
rdotool key 105:1 105:0               # Left arrow
rdotool key 106:1 106:0               # Right arrow
rdotool key 103:1 103:0               # Up arrow
rdotool key 108:1 108:0               # Down arrow
rdotool key 102:1 102:0               # Home
rdotool key 107:1 107:0               # End
rdotool key 104:1 104:0               # Page Up
rdotool key 109:1 109:0               # Page Down
```

### Function keys

```sh
rdotool key 59:1 59:0                 # F1
rdotool key 60:1 60:0                 # F2
rdotool key 88:1 88:0                 # F12
```

### Modifier combinations

```sh
# Ctrl+C
rdotool key 29:1 46:1 46:0 29:0

# Ctrl+V
rdotool key 29:1 47:1 47:0 29:0

# Ctrl+Shift+T (reopen closed tab in many browsers)
rdotool key 29:1 42:1 20:1 20:0 42:0 29:0

# Alt+Tab (switch window)
rdotool key 56:1 15:1 15:0 56:0

# Alt+F4 (close window)
rdotool key 56:1 62:1 62:0 56:0

# Ctrl+Alt+F4 (legacy VT switch on some setups)
rdotool key 29:1 56:1 62:1 62:0 56:0 29:0

# Super (Meta) — open Activities on GNOME
rdotool key 125:1 125:0

# Super+L — lock screen on many compositors
rdotool key 125:1 38:1 38:0 125:0
```

### Held key with intervening commands

You can press a modifier in one `rdotool key` invocation, run other
commands, then release it in a later invocation. The kernel /
compositor sees the press and release as separate events.

```sh
rdotool key 42:1                      # press LeftShift
rdotool type "Hello"                  # SHIFT is held — typed as upper case
rdotool key 42:0                      # release LeftShift
```

(`rdotool type "Hello"` would also press/release shift on its own
for the capital `H`; this example is just to show the held-key
pattern. A real use case would be holding Ctrl while a long sequence
of clicks or motions happens.)

## Keycode reference

These are the keycodes declared in `src/keycodes.rs` — the most
common subset of `linux/input-event-codes.h`. The full set lives in
that kernel header.

### Letters

| Key | Code | Hex   |   | Key | Code | Hex   |
| --- | ---: | ----: | - | --- | ---: | ----: |
| A   |  30  | 0x1e  |   | N   |  49  | 0x31  |
| B   |  48  | 0x30  |   | O   |  24  | 0x18  |
| C   |  46  | 0x2e  |   | P   |  25  | 0x19  |
| D   |  32  | 0x20  |   | Q   |  16  | 0x10  |
| E   |  18  | 0x12  |   | R   |  19  | 0x13  |
| F   |  33  | 0x21  |   | S   |  31  | 0x1f  |
| G   |  34  | 0x22  |   | T   |  20  | 0x14  |
| H   |  35  | 0x23  |   | U   |  22  | 0x16  |
| I   |  23  | 0x17  |   | V   |  47  | 0x2f  |
| J   |  36  | 0x24  |   | W   |  17  | 0x11  |
| K   |  37  | 0x25  |   | X   |  45  | 0x2d  |
| L   |  38  | 0x26  |   | Y   |  21  | 0x15  |
| M   |  50  | 0x32  |   | Z   |  44  | 0x2c  |

### Top-row digits

| Key | Code | Hex  |
| --- | ---: | ---: |
| 1   |   2  | 0x02 |
| 2   |   3  | 0x03 |
| 3   |   4  | 0x04 |
| 4   |   5  | 0x05 |
| 5   |   6  | 0x06 |
| 6   |   7  | 0x07 |
| 7   |   8  | 0x08 |
| 8   |   9  | 0x09 |
| 9   |  10  | 0x0a |
| 0   |  11  | 0x0b |

### Modifiers

| Key            | Code | Hex  |
| -------------- | ---: | ---: |
| LeftCtrl       |  29  | 0x1d |
| LeftShift      |  42  | 0x2a |
| LeftAlt        |  56  | 0x38 |
| LeftMeta/Super | 125  | 0x7d |
| RightCtrl      |  97  | 0x61 |
| RightShift     |  54  | 0x36 |
| RightAlt       | 100  | 0x64 |
| RightMeta      | 126  | 0x7e |
| CapsLock       |  58  | 0x3a |

### Function keys

| Key | Code | Hex  |
| --- | ---: | ---: |
| F1  |  59  | 0x3b |
| F2  |  60  | 0x3c |
| F3  |  61  | 0x3d |
| F4  |  62  | 0x3e |
| F5  |  63  | 0x3f |
| F6  |  64  | 0x40 |
| F7  |  65  | 0x41 |
| F8  |  66  | 0x42 |
| F9  |  67  | 0x43 |
| F10 |  68  | 0x44 |
| F11 |  87  | 0x57 |
| F12 |  88  | 0x58 |

### Navigation and editing

| Key       | Code | Hex  |
| --------- | ---: | ---: |
| Esc       |   1  | 0x01 |
| Tab       |  15  | 0x0f |
| Backspace |  14  | 0x0e |
| Enter     |  28  | 0x1c |
| Space     |  57  | 0x39 |
| Insert    | 110  | 0x6e |
| Delete    | 111  | 0x6f |
| Home      | 102  | 0x66 |
| End       | 107  | 0x6b |
| Page Up   | 104  | 0x68 |
| Page Down | 109  | 0x6d |
| Up        | 103  | 0x67 |
| Left      | 105  | 0x69 |
| Right     | 106  | 0x6a |
| Down      | 108  | 0x6c |

### Punctuation (US layout positions)

| Key        | Code | Hex  | Unshifted | Shifted |
| ---------- | ---: | ---: | --------- | ------- |
| Minus      |  12  | 0x0c | `-`       | `_`     |
| Equal      |  13  | 0x0d | `=`       | `+`     |
| LeftBrace  |  26  | 0x1a | `[`       | `{`     |
| RightBrace |  27  | 0x1b | `]`       | `}`     |
| Semicolon  |  39  | 0x27 | `;`       | `:`     |
| Apostrophe |  40  | 0x28 | `'`       | `"`     |
| Grave      |  41  | 0x29 | `` ` ``   | `~`     |
| Backslash  |  43  | 0x2b | `\`       | `\|`    |
| Comma      |  51  | 0x33 | `,`       | `<`     |
| Dot        |  52  | 0x34 | `.`       | `>`     |
| Slash      |  53  | 0x35 | `/`       | `?`     |

The Unshifted/Shifted columns assume the US keyboard layout; on
other layouts the *keycode* is still the same but the character the
compositor produces may differ.

For codes not listed above, refer to
`/usr/include/linux/input-event-codes.h` (or
[the Linux source](https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/tree/include/uapi/linux/input-event-codes.h))
which is the authoritative source.

## Common gotchas

- **Modifiers must be released.** If your script presses LeftCtrl
  and exits before releasing it, the user's keyboard will behave
  strangely until they press and release Ctrl manually. Always
  bracket: `29:1 ... 29:0`.
- **Order within a combination.** `Ctrl+L` is `29:1 38:1 38:0 29:0`,
  not `29:1 38:1 29:0 38:0`. Some apps tolerate the latter; many do
  not.
- **Codes are pre-layout.** `rdotool key 30:1 30:0` always emits
  KEY_A. On Dvorak the compositor will translate that to the
  character at the A *position*, which is `a` on QWERTY but `Q` on
  the Workman layout. If you want a specific character regardless
  of layout, use `rdotool type "a"`.
- **`--key-delay` applies between *each* event**, not between each
  logical keypress. A four-event combination uses three delays.
- **No `rdotool key` event reaches a window that has no focus.** If
  you previously moved the cursor or clicked outside any window,
  re-focus a text-entry surface before sending keys.

## See also

- [`rdotool type`](commands.md#type) — same effect for ASCII strings
  with automatic shift bracketing.
- [`rdotool stdin`](commands.md#stdin) — forward each typed key
  from stdin through the virtual keyboard (raw-terminal mode).
- [`rdotool click`](click.md) — the mouse-button counterpart.
- [Linux input event codes header][iek] — authoritative list of all
  keycodes.

[iek]: https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/tree/include/uapi/linux/input-event-codes.h
