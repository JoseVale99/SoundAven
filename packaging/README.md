# Local Linux builds

On x86-64 Fedora run these commands at the workspace root. Install the usual build prerequisites plus Docker, Python 3, rpm-build, dpkg, cpio, desktop-file-utils, binutils, squashfs-tools, curl and util-linux. The build reads the Cargo cache offline for notices. The AppImage runtime is SHA-256 pinned and fetched only if absent. A newer continuous runtime requires a reviewed digest.

```sh
bash packaging/compat.sh
bash packaging/linux.sh
bash packaging/verify.sh
(cd target/dist && sha256sum -c SHA256SUMS)
bash packaging/test-distros.sh
```

The verification extracts all four formats without modifying the host package database and checks executable identity, metadata, and notices. Install and uninstall validation runs in the throwaway distribution containers. These unsigned development packages require the host's PipeWire, WirePlumber, pw-dump, desktop libraries and compatible glibc. No service is enabled automatically.

Use one variant. On Fedora the RPM can be installed with `sudo dnf install ./target/dist/timbryx-0.1.0-0.dev8.x86_64.rpm` and removed with `sudo dnf remove timbryx`. For the AppImage use the executable directly or set APPIMAGE_EXTRACT_AND_RUN=1 without FUSE. Extract the tarball to a user-owned folder and run usr/bin/timbryx from there. Quit from the tray before removing. If you manually enabled timbryx.service, first run `systemctl --user disable --now timbryx.service`. User profiles are retained.

The installed user unit runs /usr/bin/timbryx. Portable variants do not install the unit. SoundAven is licensed under the [MIT License](../LICENSE). Metadata validation reports a missing homepage. The notices inventory is provisional, not a distribution clearance.

## Compatibility checks

The compatibility build uses the host Rust toolchain and PipeWire headers. At the final link it resolves libc, libm, the loader and libpipewire against Ubuntu 22.04 libraries from a disposable Docker container. The packages use the destination system's libraries at runtime. Run linux.sh immediately after compat.sh, since a normal Cargo release build can replace the binary with a host-specific build. Packaging rejects symbols newer than GLIBC_2.35.

The distribution test starts fresh x86-64 containers, verifies hashes, resolves the native package through APT or DNF, installs test tools, checks dynamic symbols and starts a private PipeWire graph. The native package, tar archive and extracted AppImage must enumerate a virtual sink. The installed service executable processes a synthetic stereo signal and the GUI must create an X11 window on Xvfb. The test then removes the native package. No host sockets or hardware are mounted. This excludes physical devices, Wayland, FUSE mounting, tray integration and systemd activation.

Default images are Ubuntu 22.04, Debian 12 and Fedora 43. Pass image names to test-distros.sh to select other local images. Set JAMMY_IMAGE to override the Ubuntu 22.04 image used for linking. Docker needs access to package repositories. The PulseAudio clients and PipeWire-Pulse are test tools only.

### Running without FUSE

Use a regular desktop account. If a previous run under another account left an extraction directory in /tmp, the AppImage runtime can report permission denied. Use a private temporary directory for the current session. Leave the other account's directory untouched.

```sh
TMPDIR="$(mktemp -d)" APPIMAGE_EXTRACT_AND_RUN=1 ./target/dist/timbryx-0.1.0-dev8-x86_64.AppImage
```

## Linux release candidate

On a clean dedicated checkout run the compatibility build, then `SOUNDAVEN_PACKAGE_CHANNEL=rc1 bash packaging/linux.sh`. This creates candidate 0.1.0-rc1 files, not a published release. Preserve the embedded executable name and package identity `timbryx` to retain existing profiles. Before distributing the AppImage, review the runtime notices and stage the corresponding source bundle alongside it. Do not upload internal Windows drivers.
