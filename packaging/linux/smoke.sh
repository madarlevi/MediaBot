#!/usr/bin/env bash
# Starts an installed copy on a virtual screen and saves a picture: smoke.sh <command> <picture.png>
# Needs Xvfb, xdotool and ImageMagick. Fails when no window appears, it stays blank, or the program ends or complains.
set -euo pipefail
export DISPLAY=:${SCREEN:-91} MEDIABOT_DATA=$(mktemp -d)
Xvfb "$DISPLAY" -screen 0 1280x800x24 >/dev/null 2>&1 &
screen=$!
trap 'kill $app $screen 2>/dev/null || true' EXIT
app=
sleep 1
log=$MEDIABOT_DATA/log
"$1" >"$log" 2>&1 < <(sleep 60) &
app=$!
timeout 20 xdotool search --sync --onlyvisible --name '^MediaBot$' >/dev/null
sleep 2
kill -0 $app
import -window root "$2"
colours=$(identify -format %k "$2")
[ "$colours" -gt 100 ] || { echo "blank window: $colours colours"; exit 1; }
[ -s "$MEDIABOT_DATA/mediabot.db" ]
# a bare container has no desktop session to ask about light or dark
if grep -v "^Error watching for xdg desktop settings" "$log"; then exit 1; fi
echo "ok: $1 opened its window ($colours colours)"
