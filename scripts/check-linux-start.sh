#!/usr/bin/env bash
# Starts an installed VELORA on a virtual screen, and checks that its core and its window came up.
# Usage: check-linux-start.sh <command> [screenshot.png]
set -uo pipefail
command=$1
picture=${2:-velora-start.png}
VELORA_DATA_DIR=$(mktemp -d)
export VELORA_DATA_DIR command picture

# shellcheck disable=SC2016
xvfb-run -a -s "-screen 0 1280x900x24" dbus-run-session -- bash -c '
  $command &
  pid=$!
  sleep 20
  import -window root "$picture"
  kill -0 $pid || { echo "VELORA ended by itself"; exit 1; }
  kill $pid
'
status=$?
find "$VELORA_DATA_DIR" -maxdepth 2 -not -path "*/webview/*"
cat "$VELORA_DATA_DIR"/logs/*
[ "$status" -eq 0 ] || exit "$status"
test -s "$VELORA_DATA_DIR/velora.sqlite3" || { echo "there is no database"; exit 1; }
grep -q 'application core started' "$VELORA_DATA_DIR"/logs/* || { echo "the core did not start"; exit 1; }
# An empty window has next to no colours.
colours=$(identify -format '%k' "$picture")
echo "$colours colours on screen"
[ "$colours" -gt 50 ] || { echo "the window stayed empty"; exit 1; }
