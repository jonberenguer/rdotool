# UAT — User Acceptance Tests

Interactive end-to-end tests for `rdotool` against a running agent
on the test host. They drive the live binary, so a human needs to
watch what happens on screen.

There are three tests, one per category of subcommand:

| Script             | Subcommand            | Verify with                |
| ------------------ | --------------------- | -------------------------- |
| `test-type.sh`     | `rdotool type`        | Focused text editor        |
| `test-key.sh`      | `rdotool key`         | Focused text editor + screenkey (optional) |
| `test-mouse.sh`    | `rdotool mousemove` + `click` | Focused paint / image editor |

Run them individually, or use `run-all.sh` to chain them with
pauses between.

## Prerequisites

1. **The Wayland libei agent is running.** This suite assumes the
   `rdotool-agent` deployment from
   [`../docs/installation.md`](../docs/installation.md). Confirm:

   ```sh
   systemctl --user status rdotool-agent.service
   # Active: active (running) — journal shows "READY"
   ```

   If you're testing the uinput path (`rdotoold`), the same scripts
   work — they only emit through the shared SOCK_DGRAM protocol —
   but `mousemove --absolute` won't appear in this suite because
   the libei backend doesn't support it yet.

2. **`rdotool` is in `$PATH`** (typically `~/.local/bin/rdotool`).

3. **An editor open for the keyboard tests.** Any text-input
   surface works:

   - GNOME Text Editor (`gnome-text-editor`)
   - GEdit (`gedit`)
   - VS Code, Kate, vim, emacs — anything that accepts keystrokes
     into a visible text area.

4. **A paint / image editor open for the mouse test.** The script
   draws a 200×200 square outline and a diagonal:

   - Krita — `sudo apt install krita`
   - GIMP — `sudo apt install gimp`
   - KolourPaint — `sudo apt install kolourpaint`
   - GNOME Drawing — `flatpak install flathub org.gnome.Drawing`

   Select a visible brush color before running the test.

5. **Optional: `wev`** (Wayland event viewer) for spot-checking the
   raw events `rdotool` emits:

   ```sh
   sudo apt install wev             # Debian/Ubuntu
   sudo dnf install wev             # Fedora
   wev                              # opens a window and logs events
   ```

   `wev` shows every key, button, and pointer event delivered to
   **its own window**. That makes it a different beast from
   screenkey (which used to be the go-to but is increasingly broken
   on modern GNOME Wayland):

   - Focus `wev` instead of the editor to see the raw event stream
     (`[14:    keyboard] key 38 (l) state 1` …). This tells you the
     event reached the compositor and was delivered.
   - Focus the editor to see the visible end-effect (text appears,
     cursor moves, etc.). The events still flow but `wev` only logs
     what arrives in *its* window.

   For the keyboard tests it's worth running once with `wev`
   focused to verify the protocol path, then again with the editor
   focused to verify the user-visible result.

   (If you specifically want a floating HUD overlay rather than an
   event log: **showmethekey** is the modern Wayland-friendly
   replacement for screenkey, available on Flathub as
   `one.alynx.showmethekey`.)

## Choosing the test zone

`rdotool`'s libei backend supports **relative pointer motion only**
(no absolute coordinates in this build). That means the mouse test
moves the cursor **from wherever you place it**, not to a fixed
screen location. You define the test zone by where you put the
physical mouse before each test starts.

How to find a safe zone in your paint editor:

- **Krita**: View → Show Rulers. Position the canvas so there are
  at least 250 pixels of empty canvas to the right and below your
  chosen starting point.
- **GIMP**: View → Show Rulers. Hover the corner of the canvas to
  read the pixel coordinates in the GIMP status bar.
- **KolourPaint**: rulers visible by default. Place cursor where
  you'd like the top-left of the test square.
- **Any app, eyeballed**: take a screenshot with `gnome-screenshot
  --area` (or `grim -g "$(slurp)"`), and use the selection's
  dimensions reported in the corner as a rough guide.

The mouse test draws within a **200×200 px** box starting at the
cursor's current position. Reserve at least 250 px of free canvas
in both `+x` and `+y` directions from your chosen starting point.

## Running the tests

Each script:

1. Prints a setup banner.
2. Prompts you to press ENTER and gives 3 seconds to focus the
   right window.
3. Runs the test with brief sleeps so you can see what's happening.
4. Prints "expected outcome" so you can grade the run.

```sh
cd uat
./test-type.sh      # then focus your editor when prompted
./test-key.sh
./test-mouse.sh

# Or chain them:
./run-all.sh
```

The scripts are short and readable — open them up to see exactly
what `rdotool` calls they make. Tweak them for your own UAT.

## Troubleshooting

- **`rdotool: is rdotoold running?`** — the agent isn't bound.
  `systemctl --user start rdotool-agent.service`.
- **Nothing happens but exit codes are 0** — the agent is reaching
  the compositor, but the wrong window has focus. Re-focus the
  intended editor / paint app and re-run.
- **Mouse test draws outside the canvas** — your starting cursor
  position was too close to the bottom-right edge. Move it
  further into the canvas and try again.
- **Cursor jumps to an unexpected position at the start of the
  mouse test** — this is fine; the agent's libei virtual pointer
  inherits its position from the live cursor when the agent boots,
  not at every test start. Just re-anchor by physically moving the
  cursor where you want it.

See also [`../docs/backends.md`](../docs/backends.md) for the broader
troubleshooting guide.
