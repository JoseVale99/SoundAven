# Local Linux builds

On x86-64 Fedora run these commands at the workspace root. Install the usual build prerequisites plus Python 3, rpm-build, dpkg, desktop-file-utils, binutils, squashfs-tools, curl and util-linux. The build reads the Cargo cache offline for notices. The AppImage runtime is SHA-256 pinned and fetched only if absent. A newer continuous runtime requires a reviewed digest.

```sh
cargo build --locked --release --bin timbryx
bash packaging/linux.sh
unshare --user --map-root-user --mount --fork bash packaging/verify.sh
(cd target/dist && sha256sum -c SHA256SUMS)
```

The verification creates private package databases and installation roots, skips dependency resolution, verifies the four extracted binaries match and removes the installed DEB and RPM. It does not change the host package database. These unsigned development packages require the host's PipeWire, WirePlumber, pw-dump, desktop libraries and compatible glibc. No service is enabled automatically.

Use one variant. On Fedora the RPM can be installed with `sudo dnf install ./target/dist/timbryx-0.1.0-0.dev1.x86_64.rpm` and removed with `sudo dnf remove timbryx`. For the AppImage use the executable directly or set APPIMAGE_EXTRACT_AND_RUN=1 without FUSE. Extract the tarball to a user-owned folder and run usr/bin/timbryx from there. Quit from the tray before removing. If you manually enabled timbryx.service, first run `systemctl --user disable --now timbryx.service`. User profiles are retained.

The installed user unit runs /usr/bin/timbryx. Portable variants do not install the unit. Project license and public homepage remain undecided. Metadata validation reports a missing homepage. The notices inventory is provisional, not a distribution clearance.
