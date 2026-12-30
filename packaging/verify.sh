#!/bin/bash
# Inspect packages without modifying the host package database or using root.
# Actual installation/uninstallation is covered by test-distros.sh.
set -euo pipefail
out="$PWD/target/dist"
tmp=$(mktemp -d "$PWD/target/extract-test.XXXXXX")
(cd "$out"; sha256sum -c SHA256SUMS)
mkdir -p "$tmp"/{deb,rpm,tar}
dpkg-deb -x "$out"/*.deb "$tmp/deb"
(cd "$tmp/rpm"; rpm2cpio "$out"/*.rpm | cpio --quiet -idm --no-absolute-filenames)
tar --no-same-owner -C "$tmp/tar" -xzf "$out"/*.tar.gz
(cd "$tmp"; "$out"/*.AppImage --appimage-extract >/dev/null)
for tree in deb rpm tar squashfs-root; do
    "$tmp/$tree/usr/bin/timbryx" --invalid >/dev/null 2> "$tmp/usage" || test "$?" -eq 2
    grep -q -- "--devices" "$tmp/usage"
    cmp "$tmp/tar/usr/bin/timbryx" "$tmp/$tree/usr/bin/timbryx"
    desktop-file-validate "$tmp/$tree/usr/share/applications/timbryx.desktop"
    test -r "$tmp/$tree/usr/lib/systemd/user/timbryx.service"
    test -r "$tmp/$tree/usr/share/icons/hicolor/scalable/apps/timbryx.svg"
    test -r "$tmp/$tree/usr/share/doc/timbryx/copyright"
done
for tree in deb rpm; do
    desktop-file-validate "$tmp/$tree/etc/xdg/autostart/soundaven.desktop"
    grep -Fx "Exec=/usr/bin/timbryx --background" "$tmp/$tree/etc/xdg/autostart/soundaven.desktop"
done
test -r "$tmp/squashfs-root/usr/share/doc/timbryx/appimage-notices/libfuse-LGPL2.txt"
echo "Verified identical binaries, metadata and notices in $tmp"
