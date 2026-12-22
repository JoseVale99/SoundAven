#!/bin/bash
set -eu
# Opt in from a running KDE session. Only the test PID receives KWin commands.
if [[ -z ${TIMBRYX_KWIN_BUS:-} ]]; then
    export TIMBRYX_KWIN_BUS=${DBUS_SESSION_BUS_ADDRESS:-unix:path=/run/user/$(id -u)/bus}
    exec dbus-run-session -- bash "$0"
fi
unset DISPLAY PIPEWIRE_REMOTE
export WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-wayland-1}"
if [[ "$WAYLAND_DISPLAY" != /* ]]; then export WAYLAND_DISPLAY="$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"; fi
host_bus=$TIMBRYX_KWIN_BUS
test -S "$WAYLAND_DISPLAY"
dir=$(mktemp -d)
export XDG_CONFIG_HOME=$dir/config XDG_RUNTIME_DIR=$dir XDG_STATE_HOME=$dir/state
export PULSE_SERVER=unix:$dir/pulse/native
trap 'kill $(jobs -pr) 2>/dev/null || true' EXIT
pipewire >"$dir/server" 2>&1 &
sleep .5
wireplumber >"$dir/wp" 2>&1 &
pipewire-pulse >"$dir/pulse.log" 2>&1 &
sleep 2
base=$(pactl load-module module-null-sink sink_name=measurement)
pactl set-default-sink measurement
sleep .6
test "$(target/release/timbryx --devices | head -1)" = measurement
mkdir -p "$XDG_CONFIG_HOME/timbryx"
python3 - <<'PY'
import json,os
with open(os.environ["XDG_CONFIG_HOME"]+"/timbryx/profile-v1.json","w") as f:
    json.dump(dict(gain=[1,2,3,4,4,4,3,3,2,1,0,0,-1,-1,-2,-2,-1,0,1,2,3,3,2,2,1,1,2,3,3,2,1],pre=-6,fx=[40,24,56,33,42],freq=1000,q=10,peak=0,bypass=False),f)
PY
export DBUS_SESSION_BUS_ADDRESS=$host_bus
target/release/timbryx >"$dir/log" 2>&1 &
pid=$!

sleep 2
bus=$(busctl --user --no-pager list|awk -v p="$pid" '$2==p && /^org.kde.StatusNotifierItem-/{print $1; exit}')
test -n "$bus"
echo "$dir $bus"
script(){ busctl --user call org.kde.KWin /Scripting org.kde.kwin.Scripting "$@"; }
act(){
local name=timbryx-test-$pid-$1
echo "for (const w of workspace.windowList()) { if(w.pid === $pid && w.caption === 'SoundAven') { $2 } }" > "$dir/$1.js"
id=$(script loadScript ss "$dir/$1.js" "$name"|cut -d' ' -f2)
busctl --user call org.kde.KWin /Scripting/Script$id org.kde.kwin.Script run || { script unloadScript s "$name"; exit 1; }
sleep .7
script unloadScript s "$name"
}

menu(){ gdbus call --session --dest "$bus" --object-path /MenuBar --method com.canonical.dbusmenu.Event "$1" clicked '<0>' 0; sleep .8; }
menu 2
pactl list short sinks|grep -w timbryx
echo "Window open"
python3 tools/load.py "$pid"
act close "w.closeWindow();"
echo "Tray"
python3 tools/load.py "$pid"
menu 5
wait "$pid"
