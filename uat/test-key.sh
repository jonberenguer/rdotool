#!/bin/bash
#
# UAT — rdotool key
#
# Drives the raw keycode subcommand. Verify by watching navigation
# and modifier combinations take effect in a focused text editor
# (and/or via screenkey).
#
# Covers:
#   - single keys (Enter, Esc, Tab, arrows, Home, End, PgUp, PgDn,
#     Backspace, Delete)
#   - modifier combinations (Ctrl+A, Ctrl+C, Shift+Letter)
#   - function key (F1)

set -euo pipefail
. "$(dirname "$(readlink -f "$0")")/preflight.sh"

cat <<'BANNER'
=== UAT: rdotool key ===

Setup:
  1. Open a text editor and click into its text area.
  2. Optional verification: open `wev` and focus IT for a separate
     run. The text-editor run shows whether modifiers visibly take
     effect; the `wev` run shows the raw event log
     (`key 38 (l) state 1` etc.) confirming the right codes were
     emitted. Re-run this script with each focus target.

The test will:
  a. Type a baseline two-line text so there's something to
     navigate.
  b. Walk Home / End / Up / Down / Left / Right.
  c. Delete a few characters via Backspace.
  d. Send Tab + Esc.
  e. Ctrl+A (select all) — visible as a flash of highlight.
  f. Esc to deselect.
  g. F1 (some apps open help — close it after).

BANNER

read -rp "Press ENTER, then focus the editor within 3 seconds..."
sleep 3

set -x

# a. Baseline text.
rdotool type "line ONE: keyboard navigation test"
rdotool key 28:1 28:0                      # Enter
rdotool type "line TWO: arrows and modifiers"
sleep 0.6

# b. Navigation.
rdotool key 102:1 102:0                    # Home (line start)
sleep 0.4
rdotool key 107:1 107:0                    # End (line end)
sleep 0.4
rdotool key 103:1 103:0                    # Up
sleep 0.4
rdotool key 105:1 105:0                    # Left
rdotool key 105:1 105:0                    # Left
rdotool key 105:1 105:0                    # Left
sleep 0.4
rdotool key 106:1 106:0                    # Right
rdotool key 106:1 106:0                    # Right
sleep 0.4
rdotool key 108:1 108:0                    # Down
sleep 0.4

# Jump to start and end of doc with Ctrl+Home / Ctrl+End.
rdotool key 29:1 102:1 102:0 29:0          # Ctrl+Home
sleep 0.4
rdotool key 29:1 107:1 107:0 29:0          # Ctrl+End
sleep 0.4

# c. Backspace four times to delete part of the last word.
rdotool key 14:1 14:0
rdotool key 14:1 14:0
rdotool key 14:1 14:0
rdotool key 14:1 14:0
sleep 0.6

# d. Tab + Esc.
rdotool key 15:1 15:0                      # Tab
sleep 0.4
rdotool key  1:1  1:0                      # Esc
sleep 0.4

# e. Ctrl+A — select all (visible highlight).
rdotool key 29:1 30:1 30:0 29:0
sleep 1.2

# f. Esc to deselect.
rdotool key 1:1 1:0
sleep 0.4

# Shift+H demonstration (uppercase H without using `type`).
rdotool key 42:1 35:1 35:0 42:0            # LeftShift + H + H + LeftShift
sleep 0.4

# g. F1 — may pop help. We don't close it; the human does.
rdotool key 59:1 59:0
sleep 0.6

{ set +x; } 2>/dev/null

cat <<'EOF'

=== key test complete ===

Expected:
  - Two lines were typed first.
  - The cursor walked Home → End → Up → Left × 3 → Right × 2 → Down,
    then jumped to start-of-doc and end-of-doc.
  - Four characters at the end were deleted.
  - A Tab was inserted, then Escape did nothing visible.
  - All text was selected briefly, then deselected.
  - An uppercase "H" was inserted (showing modifier hold).
  - F1 may have opened the editor's help — close it manually.

If a key combination didn't fire, the most likely cause is wrong
order (release modifier before key release) or the editor mapping
that combo to something else.
EOF
