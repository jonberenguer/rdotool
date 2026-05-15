#!/bin/bash
#
# UAT — rdotool mousemove + click
#
# Draws a 200x200 square outline plus a diagonal inside it. Verify
# by watching strokes appear on a paint / image editor's canvas.
#
# Covers:
#   - relative pointer motion (+x, +y, -x, -y)
#   - left click (press + release)
#   - drag (press, move, release)
#   - right click (context menu)
#   - middle click
#   - wheel scroll

set -euo pipefail
. "$(dirname "$(readlink -f "$0")")/preflight.sh"

cat <<'BANNER'
=== UAT: rdotool mousemove + click ===

Setup:
  1. Open a paint / image editor (Krita, GIMP, KolourPaint, ...).
  2. Pick a brush tool and a visible colour.
  3. Position the editor's canvas roughly in the screen centre.
  4. Move your PHYSICAL mouse to the spot on the canvas where you
     want the test to START drawing. The test moves relatively
     from there.

Test zone — the test draws inside a 200x200 px box from your
starting point, plus a diagonal stroke, plus a right-click and a
middle-click roughly 100,100 px below the start. Make sure at least
250 px of canvas is free below and to the right of your cursor.

How to find pixel-accurate zones in your editor:
  - Krita / GIMP / KolourPaint: View → Show Rulers, then hover
    over the canvas to read the cursor position in the status bar.
  - Any app: `gnome-screenshot --area` and note the box dimensions
    in the corner.

BANNER

read -rp "Press ENTER, then place your physical cursor at the canvas top-left within 3 seconds..."
sleep 3

set -x

# Single click to grab focus + anchor the virtual pointer at the
# physical cursor's location.
rdotool click 0xC0
sleep 0.4

# --- Draw a 200x200 square outline (four drag strokes). ---

# Side 1: top edge — drag right.
rdotool click 0x40                         # press left
rdotool mousemove -x 200 -y 0
rdotool click 0x80                         # release
sleep 0.4

# Side 2: right edge — drag down.
rdotool click 0x40
rdotool mousemove -x 0 -y 200
rdotool click 0x80
sleep 0.4

# Side 3: bottom edge — drag left.
rdotool click 0x40
rdotool mousemove -x -200 -y 0
rdotool click 0x80
sleep 0.4

# Side 4: left edge — drag up, back to start.
rdotool click 0x40
rdotool mousemove -x 0 -y -200
rdotool click 0x80
sleep 0.5

# --- Diagonal stroke inside the square. ---
rdotool mousemove -x 50 -y 50              # move to inner-top-left
sleep 0.3
rdotool click 0x40
rdotool mousemove -x 100 -y 100            # drag down-right
rdotool click 0x80
sleep 0.5

# --- Right click + middle click well below the canvas so the
#     context menu (if any) doesn't overlap the drawing. ---
rdotool mousemove -x -100 -y 150
sleep 0.4
rdotool click 0xC1                         # right click
sleep 0.7
rdotool key 1:1 1:0                        # Esc dismisses context menu
sleep 0.4

rdotool mousemove -x 20 -y 0
sleep 0.2
rdotool click 0xC2                         # middle click
sleep 0.4

# --- Wheel scroll: one click down, one click up. ---
rdotool mousemove -w -x 0 -y -1            # wheel "down" (one click)
sleep 0.4
rdotool mousemove -w -x 0 -y  1            # wheel "up"   (one click)
sleep 0.4

# --- Double-click ---
rdotool mousemove -x 0 -y 30
sleep 0.3
rdotool click --repeat 2 0xC0
sleep 0.4

{ set +x; } 2>/dev/null

cat <<'EOF'

=== mouse test complete ===

Expected on the canvas:
  - A 200x200 px square outline starting at your initial cursor pos.
  - A diagonal stroke from (50, 50) to (150, 150) inside the square.
  - A right-click somewhere below — the editor's context menu may
    have flashed (dismissed by Escape).
  - A middle-click — effect depends on the app (Krita: pan tool;
    GIMP: navigate or paste; etc.).
  - One wheel click down then up — visible if the editor scrolled.
  - A double-click — visible if it triggered a selection / action.

If strokes are missing, the most common cause is the virtual
pointer drifting outside the canvas during a drag; re-anchor by
moving the physical mouse before re-running.
EOF
