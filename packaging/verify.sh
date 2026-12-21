#!/bin/bash
# Package database and filesystem operations stay inside disposable roots.
set -euo pipefail
out="$PWD/target/dist"
tmp=$(mktemp -d "$PWD/target/install-test.XXXXXX")
(cd "$out"; sha256sum -c SHA256SUMS)
mkdir -p "$tmp/deb/var/lib/dpkg/"{updates,info,triggers} "$tmp/rpm" "$tmp/tar"
touch "$tmp/deb/var/lib/dpkg/"{status,available}
dpkg --log="$tmp/dpkg.log" --root="$tmp/deb" --force-not-root --force-depends -i "$out"/*.deb
rpm --define "_pkgverify_level digest" --root "$tmp/rpm" --dbpath /var/lib/rpm --initdb
rpm --define "_pkgverify_level digest" --root "$tmp/rpm" --dbpath /var/lib/rpm -i --nodeps --noscripts --notriggers "$out"/*.rpm
tar --no-same-owner -C "$tmp/tar" -xzf "$out"/*.tar.gz
(cd "$tmp"; "$out"/*.AppImage --appimage-extract >/dev/null)
for tree in deb rpm tar squashfs-root;do
    "$tmp/$tree/usr/bin/timbryx" --invalid >/dev/null 2> "$tmp/usage" || test "$?" -eq 2
    grep -q -- "--devices" "$tmp/usage"
    cmp "$tmp/tar/usr/bin/timbryx" "$tmp/$tree/usr/bin/timbryx"
    desktop-file-validate "$tmp/$tree/usr/share/applications/timbryx.desktop"
    test -r "$tmp/$tree/usr/lib/systemd/user/timbryx.service"
    test -r "$tmp/$tree/usr/share/icons/hicolor/scalable/apps/timbryx.svg"
done
dpkg --log="$tmp/dpkg.log" --root="$tmp/deb" --force-not-root --purge timbryx
rpm --define "_pkgverify_level digest" --root "$tmp/rpm" --dbpath /var/lib/rpm -e --nodeps --noscripts --notriggers timbryx
for tree in deb rpm;do
    test -z "$(find "$tmp/$tree/usr" -iname '*timbryx*' 2>/dev/null)"
done
echo "Verified in $tmp"
