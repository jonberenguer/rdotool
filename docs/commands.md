# Subcommands at a glance

`rdotool` has five subcommands. Two are documented in detail in
their own pages:

- [`key`](key.md) — raw keycode events (modifier combos, function
  keys, anything non-typing).
- [`click`](click.md) — mouse button events with full press /
  release / double-click control.

The other three are described here.

## Common environment variables

| Variable           | Effect |
| ------------------ | ------ |
| `RDOTOOL_SOCKET`   | Override the daemon socket path. Default: `$XDG_RUNTIME_DIR/.rdotool_socket`, then `/tmp/.rdotool_socket`. |
| `RDOTOOL_DEBUG`    | When set on `rdotool-agent`, prints extra diagnostic lines on startup (portal-granted devices, libei capability map). |

## `type`

Type a string by emitting key events for each character. Capital
letters are bracketed with LeftShift automatically; punctuation goes
through the same ASCII → keycode table as the typewriter would.

```sh
rdotool type "hello, world!"
rdotool type "Line one\nLine two\tTab-separated"
rdotool type -f message.txt
echo "from a pipe" | rdotool type -f -
```

Flags:

| Flag                 | Default | Effect |
| -------------------- | ------- | ------ |
| `-d`, `--key-delay`  | `20`    | Milliseconds between key events. |
| `-H`, `--key-hold`   | `20`    | Milliseconds the key is held down before release. |
| `-D`, `--next-delay` | `0`     | Milliseconds between successive positional strings. |
| `-f`, `--file`       | —       | Read the text from a file (`-` for stdin). |
| `-e`, `--escape`     | inferred | Process backslash escapes (`\n`, `\t`, `\\`, `\xHH`). Default: on for positional args, off for files. |

Notes:

- Bytes outside `0x09` (tab), `0x0a` (newline), and `0x20..0x7e`
  (printable ASCII) are silently dropped. UTF-8 multibyte sequences
  go through this filter byte-by-byte and the non-ASCII continuation
  bytes are not emitted.
- `\xHH` is a two-digit hex escape; `\x41` types `A`.
- Capital letters are emitted with LeftShift wrapped around the
  letter event, not as a separate Caps Lock toggle.

## `mousemove`

Emit relative pointer motion or wheel events.

```sh
rdotool mousemove -x 100 -y 50           # move +100 +50 from cursor pos
rdotool mousemove -x -50 -y 0            # move 50 px left
rdotool mousemove 100 50                 # positional form

rdotool mousemove -w -x 0 -y 1           # wheel one click up
rdotool mousemove -w -x 1 -y 0           # horizontal wheel right
```

Flags:

| Flag                 | Default | Effect |
| -------------------- | ------- | ------ |
| `-w`, `--wheel`      | off     | Emit wheel events instead of pointer motion. |
| `-a`, `--absolute`   | off     | Treat coords as absolute screen coordinates. **uinput-only**; on the libei backend this currently errors. |
| `-x`, `--xpos`       | —       | X coordinate / delta. |
| `-y`, `--ypos`       | —       | Y coordinate / delta. |
| —                    | —       | Positional fallback: `mousemove <x> <y>`. |

Notes:

- Without `-w`, `-x` and `-y` are pixel deltas; the client emits one
  `REL_X` + one `REL_Y` event per call.
- With `-w`, `-x` is `REL_HWHEEL` (horizontal scroll), `-y` is
  `REL_WHEEL` (vertical). One click of a wheel corresponds to
  `±1`.
- `--absolute` uses a kernel teleport trick (`REL_X = INT32_MIN`)
  that uinput honours but libei does not. If you need absolute
  positioning under libei, see the "open scope" section in
  `WAYLAND.md`.

## `stdin`

Forward each printable byte typed on stdin through the virtual
keyboard. Puts the terminal into raw / no-echo mode for the
duration; restores it on EOF, SIGINT, SIGTERM, or SIGHUP.

```sh
rdotool stdin
# Now type — keystrokes go to whatever window has focus.
# Ctrl+C exits and restores the terminal.
```

Flags:

| Flag                 | Default | Effect |
| -------------------- | ------- | ------ |
| `-H`, `--key-hold`   | `20`    | Ms each key is held before release. |
| `-d`, `--key-delay`  | `20`    | Ms between successive keystrokes. |

Notes:

- CSI escape sequences for arrow keys (`\e[A` … `\e[D`) are decoded
  and forwarded as the corresponding `KEY_UP` / `KEY_DOWN` /
  `KEY_LEFT` / `KEY_RIGHT` events.
- C0 control characters in stdin (e.g. Ctrl-letter combinations) are
  forwarded as Ctrl+letter through the virtual keyboard, mirroring
  what a real terminal does.
- If your terminal hangs in raw mode after an abnormal exit, run
  `stty sane` to recover.

## Exit status

| Code | Meaning |
| ---- | ------- |
| `0`  | Success. |
| `1`  | Runtime error from the subcommand (parse failure, daemon error, libei failure). |
| `2`  | Could not connect to the daemon. Is `rdotool-agent` or `rdotoold` running? |

## See also

- [`key.md`](key.md) — raw keycode reference.
- [`click.md`](click.md) — mouse button encoding.
- [`backends.md`](backends.md) — picking and switching between daemons.
