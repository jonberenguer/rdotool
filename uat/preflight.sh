#!/bin/bash
# Common pre-flight checks for the UAT suite. Sourced (not exec'd)
# by the test scripts via `. "$(dirname "$0")/preflight.sh"`.

set -euo pipefail

# Confirm rdotool is on PATH.
if ! command -v rdotool >/dev/null 2>&1; then
  echo "ERROR: rdotool not found on PATH." >&2
  echo "       Install per ../docs/installation.md and re-run." >&2
  exit 2
fi

# Confirm the agent's socket exists.
sock_path="${RDOTOOL_SOCKET:-${XDG_RUNTIME_DIR:-/tmp}/.rdotool_socket}"
if [ ! -S "$sock_path" ]; then
  echo "ERROR: rdotool socket not found at $sock_path" >&2
  echo "       Is rdotool-agent (or rdotoold) running?" >&2
  echo "       Try: systemctl --user status rdotool-agent.service" >&2
  exit 2
fi

# Confirm the daemon answers.
if ! rdotool --version >/dev/null 2>&1; then
  echo "ERROR: rdotool --version failed." >&2
  exit 2
fi

echo "Pre-flight OK:"
echo "  rdotool         : $(command -v rdotool)"
echo "  socket          : $sock_path"
echo "  rdotool version : $(rdotool --version)"
echo
