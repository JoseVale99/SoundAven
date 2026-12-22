#!/bin/bash
# Test adoption of an existing playback stream across engine lifecycles.
# Private PipeWire, WirePlumber, Wayland and DBus; no hardware or user streams.
set -eu
d=$(mktemp -d)
export XDG_RUNTIME_DIR="$d" XDG_CONFIG_HOME="$d/config" XDG_STATE_HOME="$d/state" XDG_CACHE_HOME="$d/cache"
export PULSE_SERVER="unix:$d/pulse/native" XDG_SESSION_TYPE=wayland
unset DISPLAY WAYLAND_DISPLAY PIPEWIRE_REMOTE
export BIN="$(realpath "${1:-target/release/timbryx}")"
mkdir -p "$XDG_CONFIG_HOME/wireplumber/wireplumber.conf.d"
echo 'wireplumber.profiles = { main = { monitor.alsa = disabled, monitor.bluez = disabled } }' > "$XDG_CONFIG_HOME/wireplumber/wireplumber.conf.d/90-isolate.conf"
timeout 65 dbus-run-session -- bash -eu <<'END'
trap 'kill $(jobs -pr) 2>/dev/null || true' EXIT
pipewire >"$XDG_RUNTIME_DIR/pw.log" 2>&1 &
sleep .5
wireplumber >"$XDG_RUNTIME_DIR/wp.log" 2>&1 &
pipewire-pulse >"$XDG_RUNTIME_DIR/pulse.log" 2>&1 &
sleep 1.5
pactl load-module module-null-sink sink_name=measurement >/dev/null
pactl set-default-sink measurement
QT_QUICK_BACKEND=software kwin_wayland --virtual --width 1100 --height 760 --socket soundaven-route-test >"$XDG_RUNTIME_DIR/kwin.log" 2>&1 &
sleep 3
export WAYLAND_DISPLAY=soundaven-route-test
pacat --playback --device=measurement --property=application.name=RouteProbe --property=media.role=music --raw --format=float32le --rate=48000 --channels=2 </dev/zero >"$XDG_RUNTIME_DIR/player.log" 2>&1 & player=$!
wait_route() {
    local target="$1"
    for i in $(seq 1 20); do
        if python3 -c 'import subprocess,json,sys
sinks={int(row.split()[0]):row.split()[1] for row in subprocess.check_output(["pactl","list","short","sinks"],text=True).splitlines()}
for stream in json.loads(subprocess.check_output(["pactl","-f","json","list","sink-inputs"],text=True)):
    if stream.get("properties",{}).get("application.name")=="RouteProbe":
        print(stream["index"],sinks.get(stream["sink"],"?"))
        sys.exit(sinks.get(stream["sink"])!=sys.argv[1])
sys.exit(1)' "$target"; then return 0; fi
        sleep .25
    done
    return 1
}
wait_route measurement
for cycle in 1 2 3; do
    "$BIN" >"$XDG_RUNTIME_DIR/app-$cycle.log" 2>&1 & app=$!
    wait_route timbryx
    sleep .4
    wait_route timbryx
    test "$(pactl get-default-sink)" = measurement
    kill "$app"; wait "$app" || true
    wait_route measurement
    kill -0 "$player"
    echo "Power cycle $cycle OK"
done
echo "Existing stream reattached after every restart; physical default unchanged."
END
