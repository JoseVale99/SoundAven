#!/usr/bin/env bash
set -euo pipefail
unset WAYLAND_DISPLAY
export DISPLAY=:168
export XDG_CONFIG_HOME=$(mktemp -d)
# Exercise close-to-exit without a StatusNotifierWatcher.
export DBUS_SESSION_BUS_ADDRESS=unix:path=$XDG_CONFIG_HOME/no-bus
export XAUTHORITY=$XDG_CONFIG_HOME/auth
touch "$XAUTHORITY"
xauth add "$DISPLAY" . "$(mcookie)"
Xvfb "$DISPLAY" -screen 0 1440x960x24 -nolisten tcp -auth "$XAUTHORITY" &
server=$!
trap 'kill $(jobs -pr) 2>/dev/null || true' EXIT
sleep .6
kill -0 "$server"
openbox --sm-disable >"$XDG_CONFIG_HOME/wm.log" 2>&1 &
sleep .6
target/debug/timbryx --settings &
pid=$!
sleep 2
win=$(xdotool search --pid "$pid" --name '^SoundAven$' | head -1)
press(){ xdotool mousemove --window "$win" "$1" 29; sleep .15; xdotool click 1; sleep .5; }
geometry(){ xdotool getwindowgeometry "$win" | grep Geometry; }
initial=$(geometry)
echo "$initial"
press 99
geometry
xprop -id "$win" _NET_WM_STATE | grep MAXIMIZED
press 99
geometry
test "$(geometry)" = "$initial"
press 65
xprop -id "$win" WM_STATE | grep Iconic
xdotool windowactivate "$win"
sleep .6
press 30
! kill -0 "$pid" 2>/dev/null || exit 1
wait "$pid"
echo "Closed cleanly"
