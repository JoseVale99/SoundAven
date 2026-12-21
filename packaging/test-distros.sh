#!/bin/bash
# No host mounts, desktop sockets or audio devices.
set -euo pipefail
test_one() (
    set -e
    id=$(docker run -d --platform linux/amd64 "$1" sleep 1800)
    trap 'docker rm -f "$id" >/dev/null' EXIT
    docker cp target/dist "$id:/packages"
    docker cp packaging/smoke-linux.sh "$id:/smoke.sh"
    docker exec "$id" bash -ec '
        cd /packages
        sha256sum -c SHA256SUMS
        if command -v apt-get; then
            export DEBIAN_FRONTEND=noninteractive
            apt-get update
            apt-get install -y --no-install-recommends ./*.deb
            apt-get install -y --no-install-recommends dbus x11-utils xvfb fonts-dejavu-core pipewire-pulse pulseaudio-utils
        else
            dnf install -y ./*.rpm
            dnf install -y dbus-daemon xwininfo xorg-x11-server-Xvfb tar gzip pipewire-pulseaudio pulseaudio-utils
        fi
        timeout 45 dbus-run-session -- bash /smoke.sh
        if command -v apt-get; then
            apt-get purge -y timbryx
        else
            dnf remove -y timbryx
        fi
        test ! -e /usr/bin/timbryx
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
