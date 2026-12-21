#!/bin/bash
set -eu
# Real StatusNotifierWatcher, isolated compositor and audio graph.
if [[ -z ${TIMBRYX_TEST_BUS:-} ]]; then
    export TIMBRYX_TEST_BUS=${DBUS_SESSION_BUS_ADDRESS:-unix:path=/run/user/$(id -u)/bus}
    exec dbus-run-session -- bash "$0"
fi
unset WAYLAND_DISPLAY
export XDG_RUNTIME_DIR=$(mktemp -d)
echo "Test artifacts: $XDG_RUNTIME_DIR"
export XDG_CONFIG_HOME=$XDG_RUNTIME_DIR/config XDG_STATE_HOME=$XDG_RUNTIME_DIR/state XDG_CACHE_HOME=$XDG_RUNTIME_DIR/cache
export DISPLAY=:174 XAUTHORITY=$XDG_RUNTIME_DIR/auth
touch "$XAUTHORITY"; xauth add "$DISPLAY" . "$(mcookie)"
Xvfb "$DISPLAY" -screen 0 1440x960x24 -nolisten tcp -auth "$XAUTHORITY" >$XDG_RUNTIME_DIR/txv 2>&1 &
server=$!
trap 'kill $(jobs -pr) 2>/dev/null || true' EXIT
sleep .5
kill -0 "$server"
WLR_BACKENDS=x11 WLR_RENDERER=pixman labwc >$XDG_RUNTIME_DIR/tkw 2>&1 &
sleep 1.5
test -S "$XDG_RUNTIME_DIR/wayland-0"
pipewire >/dev/null 2>&1 &
sleep .4
wireplumber >/dev/null 2>&1 &
pipewire-pulse >/dev/null 2>&1 &
sleep 1
export PULSE_SERVER=unix:$XDG_RUNTIME_DIR/pulse/native
pactl load-module module-null-sink sink_name=Studio_Monitor
pactl set-default-sink Studio_Monitor
sleep .4
test "$(target/debug/timbryx --devices | head -1)" = Studio_Monitor
export DBUS_SESSION_BUS_ADDRESS="$TIMBRYX_TEST_BUS"
mkdir -p "$XDG_CONFIG_HOME/timbryx"
echo '{"gain":[0,0,0,0,0,0,0,0,0,0],"pre":0,"fx":[0,0,0,0,0],"freq":1000,"q":10,"peak":6,"bypass":false}' > "$XDG_CONFIG_HOME/timbryx/profile-v1.json"
env -u DISPLAY WAYLAND_DISPLAY=wayland-0 WAYLAND_DEBUG=client target/debug/timbryx >$XDG_RUNTIME_DIR/twl 2>&1 &
pid=$!
sleep 2
bus=$(busctl --user --no-pager list | awk -v p="$pid" '$2==p && /^org.kde.StatusNotifierItem-/{print $1; exit}')
echo "tray=$bus"
test -n "$bus"
gdbus call --session --dest "$bus" --object-path /MenuBar --method com.canonical.dbusmenu.GetLayout 0 1 "['label']"
function click(){ xdotool mousemove "$1" "$2"; sleep .2; xdotool click 1; sleep .6; }
click 99 30
click 99 30
click 65 30
for op in set_maximized unset_maximized set_minimized;do
    grep -F ".$op()" "$XDG_RUNTIME_DIR/twl"
done
function menu(){ gdbus call --session --dest "$bus" --object-path /MenuBar --method com.canonical.dbusmenu.Event "$1" clicked '<0>' 0; sleep .8; }
function activate(){ gdbus call --session --dest "$bus" --object-path /StatusNotifierItem --method org.kde.StatusNotifierItem.Activate 0 0; sleep 1; }
activate
sleep .6
menu 2
pactl list short sinks|grep -w timbryx
click 30 30
test "$(grep -c "xdg_toplevel[#@][0-9]*\.destroy()" $XDG_RUNTIME_DIR/twl)" -ge 2
kill -0 "$pid"
python3 - <<'PY'
import math,subprocess,array,time
args=['--raw','--rate=48000','--channels=2','--format=float32le']
rec=subprocess.Popen(['parec','-d','Studio_Monitor.monitor',*args],stdout=subprocess.PIPE)
wave=array.array('f',[.1*math.sin(math.tau*(i//2)/48) for i in range(96000)])
import threading
player=threading.Thread(target=lambda:subprocess.run(['pacat','-d','timbryx',*args],input=wave.tobytes(),check=True))
player.start()
data=array.array('f',rec.stdout.read(48000*8*2))
rec.terminate()
player.join()
print('peak',max(data))
assert .19<max(data)<.21
energy=sum(x*x for x in data)/96000
print('mean square over tone duration',energy)
assert .018<energy<.022
PY
menu 3
gdbus call --session --dest "$bus" --object-path /MenuBar --method com.canonical.dbusmenu.GetProperty 3 toggle-state | grep '1'
menu 3
menu 1
test "$(grep -c "get_toplevel(new" $XDG_RUNTIME_DIR/twl)" -ge 3
menu 5
wait "$pid"
if pactl list short sinks|grep -w timbryx;then exit 3;fi
echo 'Quit OK'
