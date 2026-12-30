#!/bin/bash
# Run only in a disposable container with dbus-run-session.
set -euo pipefail
cd "${TIMBRYX_PACKAGES:-/packages}"
. /etc/os-release
echo "$PRETTY_NAME / $(getconf GNU_LIBC_VERSION)"
pipewire --version
ldd -r /usr/bin/timbryx >links 2>&1
cat links
if grep -Eq 'not found|undefined symbol' links; then exit 1; fi
export DISPLAY=:98
# WirePlumber 0.4 watches these logind directories even in headless images.
mkdir -p /run/systemd/{seats,sessions,users,machines}
XDG_RUNTIME_DIR=$(mktemp -d)
export XDG_RUNTIME_DIR
export XDG_CONFIG_HOME="$XDG_RUNTIME_DIR/config" XDG_CACHE_HOME="$XDG_RUNTIME_DIR/cache"
# Keep AppImage extraction private to this run, including when testing as root.
export TMPDIR="$XDG_RUNTIME_DIR"
trap 'kill $(jobs -p) 2>/dev/null || true' EXIT
Xvfb :98 -screen 0 1280x900x24 -nolisten tcp &
pipewire >pw.log 2>&1 &
sleep 1
wireplumber >wp.log 2>&1 &
manager=$!
pipewire-pulse >pulse.log 2>&1 &
export PULSE_SERVER=unix:$XDG_RUNTIME_DIR/pulse/native
sleep 1
kill -0 "$manager" || { cat wp.log; exit 1; }
pactl load-module module-null-sink sink_name=measurement
sleep 1
tar -xzf ./*.tar.gz
for exe in /usr/bin/timbryx ./usr/bin/timbryx ./*.AppImage; do
    echo "Checking $exe"
    APPIMAGE_EXTRACT_AND_RUN=1 timeout 10 "$exe" --devices | grep -x measurement
done
timbryx --service measurement &
engine=$!
sleep 2
pw-dump >nodes
grep -E '"node.name": "(timbryx|timbryx.output)"' nodes
grep -q '"node.name": "timbryx.output"' nodes
# One second of quiet stereo 1 kHz square wave, signed 16-bit PCM.
printf -v cycle '\\000\\002\\000\\002%.0s' {1..24}
printf -v negative '\\000\\376\\000\\376%.0s' {1..24}
# Bash strings cannot hold NUL bytes, expand escapes only at output.
printf "$cycle$negative%.0s" {1..1000} >tone.raw
# Repeat after the default session manager suspend interval. A live node
# and correct links alone did not catch the silent second run on Debian.
check_audio() {
    local sink=$1
    sleep .8
    parec --raw -d "$sink.monitor" --rate=48000 --channels=2 --format=s16le --latency-msec=40 >capture.raw &
    rec=$!
    sleep .5
    timeout 6 pacat --raw -d timbryx --rate=48000 --channels=2 --format=s16le --latency-msec=40 <tone.raw &
    player=$!
    sleep .4
    pw-link -l | tee connections
    grep -Fq "$sink:playback_FL" connections
    grep -q "timbryx.output:output_FL" connections
    grep -q "timbryx:playback_FL" connections
    wait "$player"
    sleep .3
    kill "$rec"
    wait "$rec" || true
    od -An -v -t d2 capture.raw | awk '{for(i=1;i<=NF;i++) if ($i>100 || $i< -100) n++} END{print "Signal samples:",n+0; exit(n<86400 || n>105600)}'
}
check_audio measurement
sleep 8
check_audio measurement
# Older WirePlumber versions ignore target.object. Measure the destination,
# even when pw-dump already shows the correct target on the stream.
phones=$(pactl load-module module-null-sink sink_name=usb_headphones)
check_audio usb_headphones
pactl unload-module "$phones"
check_audio measurement
kill "$engine"
wait "$engine" || test $? -eq 143
# Test the installed login launcher and reversible per-user startup preference.
timbryx --register-autostart
grep -Fx 'Hidden=false' "$XDG_CONFIG_HOME/autostart/soundaven.desktop"
timbryx --unregister-autostart
grep -Fx 'Hidden=true' "$XDG_CONFIG_HOME/autostart/soundaven.desktop"
timbryx --register-autostart
python3 /tray-test.py "$XDG_RUNTIME_DIR/tray-name" >tray.log 2>&1 &
watcher=$!
for attempt in {1..25}; do
    kill -0 "$watcher"
    if gdbus call --session --dest org.kde.StatusNotifierWatcher --object-path /StatusNotifierWatcher --method org.freedesktop.DBus.Properties.Get org.kde.StatusNotifierWatcher IsStatusNotifierHostRegistered >/dev/null 2>&1; then break; fi
    sleep .2
done
# The first login process has no mixer window, but it has a tray host and an audio sink.
timbryx --background >background.log 2>&1 &
gui=$!
for attempt in {1..50}; do
    kill -0 "$gui"
    if test -s "$XDG_RUNTIME_DIR/tray-name" && pactl list short sinks | grep -wq timbryx; then break; fi
    sleep .2
done
test -s "$XDG_RUNTIME_DIR/tray-name"
test "$(pactl list short sinks | grep -wc timbryx)" -eq 1
sleep 1
if xwininfo -root -tree | grep -F '"SoundAven"'; then echo "Background unexpectedly opened a window"; exit 1; fi
timeout 5 timbryx --background
test "$(pactl list short sinks | grep -wc timbryx)" -eq 1
check_audio measurement
# A manual launcher reveals the primary rather than creating another engine.
timeout 5 timbryx
for attempt in {1..35}; do
    kill -0 "$gui"
    xwininfo -root -tree >windows
    if grep -F '"SoundAven"' windows; then
        test "$(pactl list short sinks | grep -wc timbryx)" -eq 1
        echo 'PASS: login tray, audio, duplicate prevention, manual reveal'
        exit 0
    fi
    sleep .2
done
cat windows background.log tray.log
exit 1
