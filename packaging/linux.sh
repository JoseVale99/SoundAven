#!/bin/bash
# Run from the repository root. Build locally only.
set -euo pipefail
test "$(uname -m)" = x86_64
version=0.1.0
# Keep the older development naming available while preparing a release candidate.
case "${SOUNDAVEN_PACKAGE_CHANNEL:-dev8}" in
    dev8) release=0.dev8; deb_version="$version~dev8"; deb_filename_version="$deb_version"; suffix=dev8; product=timbryx ;;
    rc1|rc2) suffix="$SOUNDAVEN_PACKAGE_CHANNEL"; release="0.$suffix"; deb_version="$version~$suffix"; deb_filename_version="$version-$suffix"; product=soundaven ;;
    *) echo "Unsupported package channel" >&2; exit 2 ;;
esac
out=$PWD/target/dist
work=$(mktemp -d "$PWD/target/package.XXXXXX")
root=$work/tree
name=$product-$version-$suffix-x86_64
mkdir -p "$out"
bin=target/release/timbryx
test -x "$bin"
install -Dm755 "$bin" "$root/usr/bin/timbryx"
strip "$root/usr/bin/timbryx"
glibc=$(objdump -T "$root/usr/bin/timbryx" |grep -oE 'GLIBC_[0-9.]+'|sort -Vu|tail -1|cut -d_ -f2)
if [[ -z "$glibc" || $(printf '%s\n' "$glibc" 2.35 | sort -V | tail -1) != 2.35 ]]; then
    echo "Unsupported glibc requirement ($glibc). Run bash packaging/compat.sh first." >&2
    exit 1
fi
echo "Maximum required GLIBC symbol version: $glibc"
install -Dm644 assets/timbryx.svg "$root/usr/share/icons/hicolor/scalable/apps/timbryx.svg"
install -Dm644 packaging/timbryx.desktop "$root/usr/share/applications/timbryx.desktop"
install -Dm644 packaging/*.metainfo.xml "$root/usr/share/metainfo/io.timbryx.Timbryx.metainfo.xml"
install -Dm644 packaging/timbryx.service "$root/usr/lib/systemd/user/timbryx.service"
sed -i 's|%h/.local/bin/|/usr/bin/|' "$root/usr/lib/systemd/user/timbryx.service"
doc=$root/usr/share/doc/timbryx
mkdir -p "$doc/docs"
cp README*.md "$doc"
mkdir -p "$doc/assets"
cp assets/timbryx.svg "$doc/assets/"
mkdir -p "$doc/packaging"
cp packaging/README.md "$doc/packaging/"
cp docs/{appearance,mixer,mode10,mode15}.png docs/status.md "$doc/docs"
cp LICENSE "$doc/LICENSE"
cp LICENSE "$doc/copyright"
python3 packaging/notices.py >>"$doc/copyright"
tar --owner=0 --group=0 -C "$root" -czf "$out/$name.tar.gz" usr
mkdir -p "$work/rpm"
cat >"$work/timbryx.spec" <<SPEC
%global debug_package %{nil}
%global __os_install_post %{nil}
Name: timbryx
Version: $version
Release: $release
Summary: Stereo equalizer for PipeWire
URL: https://soundaven.dev.ar/
License: MIT
Recommends: pipewire-pulseaudio
Requires: pulseaudio-utils, pipewire-utils, wireplumber, libxkbcommon, fontconfig, libwayland-client, libX11, libxcb, libxkbcommon-x11, libXcursor, libXi, libXrandr
%description
SoundAven desktop equalizer (Linux pre-release build).
%install
mkdir -p %{buildroot}
cp -a "$root/usr" %{buildroot}/
install -Dm644 "$PWD/packaging/soundaven-autostart.desktop" %{buildroot}/etc/xdg/autostart/soundaven.desktop
%files
/usr/bin/timbryx
/etc/xdg/autostart/soundaven.desktop
/usr/share/applications/timbryx.desktop
/usr/share/icons/hicolor/scalable/apps/timbryx.svg
/usr/share/metainfo/io.timbryx.Timbryx.metainfo.xml
/usr/share/doc/timbryx
/usr/lib/systemd/user/timbryx.service
SPEC
rpmbuild --define "_tmppath $work" --define "_topdir $work/rpm" -bb "$work/timbryx.spec"
cp "$work"/rpm/RPMS/x86_64/*.rpm "$out/$product-$version-$release.x86_64.rpm"
cp -a "$root" "$work/deb"
install -Dm644 packaging/soundaven-autostart.desktop "$work/deb/etc/xdg/autostart/soundaven.desktop"
mkdir "$work/deb/DEBIAN"
cat > "$work/deb/DEBIAN/control" <<CONTROL
Package: timbryx
Version: $deb_version
Section: sound
Priority: optional
Architecture: amd64
Maintainer: SoundAven local build <local@localhost.invalid>
Homepage: https://soundaven.dev.ar/
Recommends: pipewire-pulse
Depends: pulseaudio-utils, libc6 (>= $glibc), libgcc-s1, libpipewire-0.3-0 | libpipewire-0.3-0t64, pipewire-bin, wireplumber, libxkbcommon0, libfontconfig1, libwayland-client0, libx11-6, libxcb1, libxkbcommon-x11-0, libxcursor1, libxi6, libxrandr2
Description: Stereo equalizer for PipeWire
 Linux pre-release build with an Iced mixer and optional user service.
CONTROL
dpkg-deb --root-owner-group -Zxz --build "$work/deb" "$out/${product}_${deb_filename_version}_amd64.deb"
runtime=target/tools/runtime-x86_64
bash packaging/fetch-runtime.sh
cp -a "$root" "$work/AppDir"
app=$work/AppDir
cp -a packaging/appimage-notices "$app/usr/share/doc/timbryx/"
cp assets/timbryx.svg packaging/timbryx.desktop "$app/"
ln -s timbryx.svg "$app/.DirIcon"
ln -s usr/bin/timbryx "$app/AppRun"
image="$out/$name.AppImage"
mksquashfs "$app" "$work/data.squashfs" -noappend -no-progress -all-root -comp gzip
cat "$runtime" "$work/data.squashfs" >"$image"
chmod +x "$image"
(cd "$out"; sha256sum *.rpm *.deb *.AppImage *.tar.gz >SHA256SUMS)
