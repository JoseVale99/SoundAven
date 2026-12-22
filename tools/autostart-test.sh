#!/bin/bash
set -eu
d=$(mktemp -d)
export XDG_RUNTIME_DIR=$d XDG_CONFIG_HOME=$d/config XDG_STATE_HOME=$d/state XDG_CACHE_HOME=$d/cache PULSE_SERVER=unix:$d/pulse/native
unset DISPLAY WAYLAND_DISPLAY PIPEWIRE_REMOTE
export BIN="$(realpath target/release/timbryx)"
mkdir -p "$XDG_CONFIG_HOME/wireplumber/wireplumber.conf.d"
echo 'wireplumber.profiles = { main = { monitor.alsa = disabled, monitor.bluez = disabled } }' > "$XDG_CONFIG_HOME/wireplumber/wireplumber.conf.d/90-isolate.conf"
timeout 35 dbus-run-session -- bash -eu <<'END'
trap 'kill $(jobs -pr) 2>/dev/null || true' EXIT
pipewire >"$XDG_RUNTIME_DIR/pw.log" 2>&1 &
sleep .5
wireplumber >"$XDG_RUNTIME_DIR/wp.log" 2>&1 &
pipewire-pulse >"$XDG_RUNTIME_DIR/pulse.log" 2>&1 &
sleep 1.5
pactl load-module module-null-sink sink_name=measurement >/dev/null
pactl set-default-sink measurement
QT_QUICK_BACKEND=software kwin_wayland --virtual --width 1100 --height 760 --socket soundaven-test >"$XDG_RUNTIME_DIR/kwin.log" 2>&1 &
sleep 3
export WAYLAND_DISPLAY=soundaven-test XDG_SESSION_TYPE=wayland
test -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"
"$BIN" >"$XDG_RUNTIME_DIR/app.log" 2>&1 & app=$!
for i in $(seq 1 20); do
  pactl list short sinks | grep -w timbryx && break
  kill -0 "$app"
  sleep .4
done
pactl list short sinks | grep -w timbryx
test "$(pactl get-default-sink)" = measurement
echo "Automatic startup created sink; default unchanged"
kill "$app"; wait "$app" || true
sleep 1
"$BIN" --settings >"$XDG_RUNTIME_DIR/settings.log" 2>&1 & preferences=$!
sleep 4
kill -0 "$preferences"
if pactl list short sinks | grep -w timbryx; then exit 1; fi
echo "Settings-only launcher did not start audio"
END
