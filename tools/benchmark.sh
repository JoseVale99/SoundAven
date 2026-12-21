#!/bin/bash
# Private PipeWire server. No default audio settings are changed on the desktop.
set -eu
export XDG_RUNTIME_DIR=$(mktemp -d)
export XDG_CONFIG_HOME=$XDG_RUNTIME_DIR/config XDG_STATE_HOME=$XDG_RUNTIME_DIR/state
export PULSE_SERVER=unix:$XDG_RUNTIME_DIR/pulse/native
unset PIPEWIRE_REMOTE
mkdir -p target/tools "$XDG_CONFIG_HOME/timbryx"
gcc -O2 tools/monitor.c -o target/tools/monitor $(pkg-config --libs --cflags libpipewire-0.3)
dbus-run-session -- bash -eu <<'END'
trap 'kill $(jobs -pr) 2>/dev/null || true' EXIT
pipewire >"$XDG_RUNTIME_DIR/pw.log" 2>&1 &
sleep .5
wireplumber >/dev/null 2>&1 &
pipewire-pulse >/dev/null 2>&1 &
sleep 1
pactl load-module module-null-sink sink_name=measurement
python3 - <<'PY'
import json,os
with open(os.environ["XDG_CONFIG_HOME"]+"/timbryx/profile-v1.json","w") as f:
    json.dump(dict(gain=[1,2,3,4,4,4,3,3,2,1,0,0,-1,-1,-2,-2,-1,0,1,2,3,3,2,2,1,1,2,3,3,2,1],pre=-6,fx=[40,24,56,33,42],freq=1000,q=10,peak=0,bypass=False),f)
PY
target/release/timbryx --service measurement &
pid=$!
sleep 1
pw-link -o|grep -E 'timbryx|measurement'
target/tools/monitor 14 > "$XDG_RUNTIME_DIR/samples" &
probe=$!
sleep .4
pw-link timbryx:monitor_FL tim_probe:in
pw-link measurement:monitor_FL tim_probe:out
python3 tools/load.py "$pid" &
load=$!
wait "$load"
wait "$probe"
python3 tools/analyze.py "$XDG_RUNTIME_DIR/samples"
END
