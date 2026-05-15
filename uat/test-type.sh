#!/bin/bash
#
# UAT — rdotool type
#
# Types a series of strings into the focused window. Verify by
# watching them appear in a text editor (and/or via screenkey).
#
# Covers:
#   - plain ASCII
#   - mixed case (auto-shift bracketing)
#   - digits
#   - symbol characters covered by keymap.rs
#   - escape sequences (\n, \t, \\, \xHH)
#   - multi-line text via -f via stdin

set -euo pipefail
. "$(dirname "$(readlink -f "$0")")/preflight.sh"

cat <<'BANNER'
=== UAT: rdotool type ===

Setup:
  1. Open a text editor (gnome-text-editor, gedit, kate, vim, ...).
  2. Click into its text area so it has focus.
  3. Optional: open `wev` in another window. Focus the editor (not
     `wev`) for this test — you want the text to land in the editor.
     `wev` is useful if you want to see the raw event log instead;
     just focus its window and re-run.

The test will type these in order, with a pause between:
  1. Plain hello world.
  2. Mixed case "Hello, World!" — exercises auto-shift bracketing.
  3. Digit sweep 0..9.
  4. Symbol sweep over ASCII punctuation supported by keymap.rs.
  5. Escape-sequence demo: literal `\n` becomes newline,
     `\t` becomes tab, `\\` becomes a single backslash.
  6. Hex escape: `\x41` types `A`.
  7. Piped text via `rdotool type -f -`.

BANNER

read -rp "Press ENTER, then focus the editor within 3 seconds..."
sleep 3

set -x

# 1. Plain.
rdotool type "hello world"
sleep 0.6

# Press Enter to start a new line.
rdotool key 28:1 28:0
sleep 0.3

# 2. Mixed case — `H` and `W` get LEFTSHIFT bracketing automatically.
rdotool type "Hello, World!"
sleep 0.6
rdotool key 28:1 28:0
sleep 0.3

# 3. Digits.
rdotool type "0123456789"
sleep 0.6
rdotool key 28:1 28:0
sleep 0.3

# 4. Symbol sweep. Single-quoted so bash leaves the characters alone.
rdotool type '!@#$%^&*()-_=+[]{};:'"'"'",.<>/?'
sleep 0.6
rdotool key 28:1 28:0
sleep 0.3

# 5. Escape sequences. Default `-e` is on for positional args, so:
#    `\n` -> Enter, `\t` -> Tab, `\\` -> a backslash.
rdotool type "line A\nline B\tcolumn 2\\backslash"
sleep 0.6
rdotool key 28:1 28:0
sleep 0.3

# 6. Hex escape — 0x41 is the letter 'A'.
rdotool type "hex \x41 \x42 \x43 = A B C"
sleep 0.6
rdotool key 28:1 28:0
sleep 0.3

# 7. Piped text via stdin.
printf 'piped line one\npiped line two\n' | rdotool type -f -

{ set +x; } 2>/dev/null

cat <<'EOF'

=== type test complete ===

Expected in the editor (one block per step, separated by Enter):

  hello world
  Hello, World!
  0123456789
  !@#$%^&*()-_=+[]{};:'",.<>/?
  line A
  line B   column 2\backslash
  hex A B C = A B C
  piped line one
  piped line two

If any character is missing or wrong, note which one and report
back — the most likely cause is a keymap.rs entry or a shift-state
bug for that specific symbol.
EOF
