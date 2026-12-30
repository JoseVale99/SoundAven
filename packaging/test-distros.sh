#!/bin/bash
# No host mounts, desktop sockets or audio devices.
set -euo pipefail
test_one() (
    set -e
    id=$(docker run -d --platform linux/amd64 "$1" sleep 1800)
    trap 'docker rm -f "$id" >/dev/null' EXIT
    docker cp target/dist "$id:/packages"
    docker cp packaging/smoke-linux.sh "$id:/smoke.sh"
    docker cp packaging/tray-test.py "$id:/tray-test.py"
    docker exec "$id" bash -ec '
        cd /packages
        sha256sum -c SHA256SUMS
        if command -v apt-get; then
            export DEBIAN_FRONTEND=noninteractive
            apt-get update
            apt-get install -y --no-install-recommends ./*.deb
            apt-get install -y --no-install-recommends dbus x11-utils xvfb fonts-dejavu-core pipewire-pulse pulseaudio-utils python3-dbus python3-gi libglib2.0-bin
        else
            dnf install -y ./*.rpm
            dnf install -y dbus-daemon xwininfo xorg-x11-server-Xvfb tar gzip pipewire-pulseaudio pulseaudio-utils python3-dbus python3-gobject glib2
        fi
        test -f /etc/xdg/autostart/soundaven.desktop
        grep -Fx "Exec=/usr/bin/timbryx --background" /etc/xdg/autostart/soundaven.desktop
        timeout 70 dbus-run-session -- bash /smoke.sh
        if command -v apt-get; then
            apt-get purge -y timbryx
        else
            dnf remove -y timbryx
        fi
        test ! -e /usr/bin/timbryx
        test ! -e /etc/xdg/autostart/soundaven.desktop
        test ! -e /usr/lib/systemd/user/timbryx.service
        test ! -e /usr/share/applications/timbryx.desktop
        echo "Uninstall OK"
    '
)
if (( $# == 0 )); then
    set -- ubuntu:22.04 debian:12 registry.fedoraproject.org/fedora:43
fi
for image in "$@"; do
    echo "Testing $image"
    test_one "$image"
done
