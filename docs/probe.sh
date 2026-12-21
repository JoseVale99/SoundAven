#!/bin/bash
set -eu
export XDG_RUNTIME_DIR=$(mktemp -d)
export PULSE_SERVER=unix:$XDG_RUNTIME_DIR/pulse/native
unset PIPEWIRE_REMOTE
dbus-run-session -- bash -eu <<'END'
pipewire >/dev/null 2>&1 &
sleep .5
wireplumber >/dev/null 2>&1 &
pipewire-pulse >/dev/null 2>&1 &
trap 'kill $(jobs -p) 2>/dev/null || true' EXIT
sleep 1
pactl load-module module-null-sink sink_name=measurement
target/debug/examples/probe &
probe=$!
sleep 1
pactl list short sinks
python3 - <<'PY'
import math,subprocess,array,time
args=['--raw','--rate=48000','--channels=2','--format=float32le']
rec=subprocess.Popen(['parec','-d','measurement.monitor',*args],stdout=subprocess.PIPE)
wave=array.array('f',[.1*math.sin(math.tau*(i//2)/48) for i in range(96000)])
import threading
player=threading.Thread(target=lambda:subprocess.run(['pacat','-d','timbryx',*args],input=wave.tobytes(),check=True))
player.start()
data=array.array('f',rec.stdout.read(48000*8*2))
rec.terminate()
player.join()
print('peak',max(data))
assert .19<max(data)<.21
PY
wait $probe
pactl list short sinks
END
