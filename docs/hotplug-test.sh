#!/bin/bash
set -eu
export XDG_RUNTIME_DIR=$(mktemp -d)
export XDG_CONFIG_HOME=$XDG_RUNTIME_DIR/config
export XDG_STATE_HOME=$XDG_RUNTIME_DIR/state
export PULSE_SERVER=unix:$XDG_RUNTIME_DIR/pulse/native
unset PIPEWIRE_REMOTE
dbus-run-session -- bash -eu <<'END'
start_server(){
pipewire >/dev/null 2>&1 &
server=$!
sleep .5
wireplumber >/dev/null 2>&1 &
manager=$!
pipewire-pulse >/dev/null 2>&1 &
pulse=$!
sleep 1
}
trap 'kill $(jobs -p) 2>/dev/null || true' EXIT
start_server
mkdir -p "$XDG_CONFIG_HOME/timbryx"
echo '{"gain":[0,0,0,0,0,0,0,0,0,0],"pre":0,"fx":[0,0,0,0,0],"freq":1000,"q":10,"peak":6,"bypass":false}' > "$XDG_CONFIG_HOME/timbryx/profile-v1.json"
base=$(pactl load-module module-null-sink sink_name=measurement)
target/debug/timbryx --service measurement &
service=$!
sleep 1
. docs/measure-route.sh
measure measurement
for i in 1 2; do
phones=$(pactl load-module module-null-sink sink_name=usb_headphones)
measure usb_headphones
pactl unload-module "$phones"
measure measurement
done
pactl unload-module "$base"
sleep .7
test "$(sink)" = "$original"
pactl load-module module-null-sink sink_name=measurement
measure measurement
echo "Virtual sink ID $original preserved"
kill "$pulse" "$manager" "$server"
wait "$server" || true
sleep 1
kill -0 "$service"
start_server
pactl load-module module-null-sink sink_name=measurement
for i in {1..30}; do
    original=$(sink)
    if test -n "$original"; then break; fi
    sleep .2
done
test -n "$original"
measure measurement
echo "Server restart recovered"
END
