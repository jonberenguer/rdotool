#!/bin/bash
#
# UAT — chain all three test scripts with pauses between.

set -euo pipefail
dir="$(dirname "$(readlink -f "$0")")"

cat <<'BANNER'
=== rdotool UAT — full suite ===

This runs the three test scripts in order:
  1. test-type.sh   (focus a text editor)
  2. test-key.sh    (same text editor)
  3. test-mouse.sh  (focus a paint / image editor)

Between each test you'll be prompted to switch focus to the right
window. Read the per-test setup banners before pressing ENTER.

BANNER

read -rp "Press ENTER to start the suite..."

"$dir/test-type.sh"
echo
read -rp "Press ENTER for the KEY test (still in a text editor)..."

"$dir/test-key.sh"
echo
read -rp "Press ENTER for the MOUSE test (switch to a paint editor)..."

"$dir/test-mouse.sh"

cat <<'EOF'

=== UAT suite complete ===

If any test misbehaved, re-run it individually:
  ./test-type.sh    ./test-key.sh    ./test-mouse.sh
EOF
