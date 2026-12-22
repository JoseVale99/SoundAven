# SoundAven

![SoundAven logo](assets/timbryx.svg)


**A stereo equalizer for Linux with native PipeWire routing, a Rust DSP engine and an Iced desktop interface.** Choose 10, 15 or 31 bands, shape the curve by dragging and save the entire setup under a name.

[Guía en español](README.es.md) · [Appearance](docs/appearance.png) · [Validation log](docs/status.md)

![SoundAven processing a test signal with a custom 31-band profile](docs/mixer.png)

The mixer shows the Electronic preset converted to 31 bands, with a test signal on a private PipeWire server. Use the 10, 15 and 31 buttons to change resolution. The visualizer pauses while you select a preset or preview themes. Audio processing continues.

> SoundAven was previously called Timbryx. The program, service and audio node identifiers still use `timbryx` so existing profiles and routes keep working.

[Windows development preview (experimental)](docs/windows-preview.md).

## Run locally (Linux)

Use a current stable Rust toolchain, Cargo, a C compiler, pkg-config and PipeWire headers (pipewire-devel on Fedora or libpipewire-0.3-dev on Debian/Ubuntu). You need PipeWire, WirePlumber and pw-dump in your desktop session.

```sh
cargo run --release --locked
```

1. Turn the volume down. SoundAven activates automatically on normal launch when a physical output is available. Use the output selector to switch devices while running, or the round power button to disable effects while original audio continues.
2. The mixer uses `pactl` (pulseaudio-utils) and pipewire-pulse to connect compatible players on that output at startup and when playback starts. Your system default stays unchanged. Disable automatic connection in Settings before starting the engine to route manually.
3. Watch for **Processing audio** and a moving spectrum. If silent, select SoundAven in the player's output settings. Keep SoundAven's own playback on the physical output. Disable Bypass to hear changes.

## Portable and automatic presets

Use Import or Export next to the preset picker to share a versioned SoundAven JSON file. Imports validate every setting and use a new name if a preset already exists; they never apply automatically to your live mix. Choose a saved preset and use **Use profile for this output** to recall it when that device is routed again. The explicitly remembered session takes precedence when starting the app. Pausing or restarting the engine on the same physical output preserves the current EQ. Automatic presets apply only to actual subsequent output changes, and unsaved edits take precedence. The output dropdown can pin an available device while the engine runs, or choose Auto to follow the default routing policy. The spectrum indicates actual peak limiter intervention; reduce preamp if it appears repeatedly.

## Headphone switching

While the engine runs, a newly connected sink identified as headphones takes priority. Disconnecting it can return sound to the originally selected speakers. Select headphones before starting if you want SoundAven to wait for them instead. The virtual input survives output changes. After a PipeWire restart the engine retries automatically, but applications may need routing back to SoundAven.

Detection relies on node names, descriptions and form factors. Some models need manual selection. WirePlumber handles analog jack changes within a single node.

## Shape and save a sound

| Mode | Frequency range | Use |
| --- | --- | --- |
| [10 bands](docs/mode10.png) | 31 Hz – 16 kHz | Broad tonal changes |
| [15 bands](docs/mode15.png) | 25 Hz – 16 kHz | Finer adjustments |
| [31 bands](docs/mixer.png) | 20 Hz – 20 kHz | Third-octave adjustments |

Drag a point up or down within ±12 dB. Right-click to zero it. Switching modes interpolates gains on a logarithmic frequency scale. Save a copy before reducing the band count to preserve narrow adjustments. The curve connects gain settings. The spectrum above it measures processed audio.

- **Save as preset** stores the band count, gains, preamp, parametric filter, five effects and bypass. Enter a new name to keep a variation. **Update preset** replaces the named custom entry. Factory names are reserved.
- **Remember on launch** writes the startup state without changing the library. **Undo changes** returns to the last selected or saved settings. Saving a named preset also saves the session. The status line indicates unsaved changes and unavailable actions are disabled. Search the preset selector by name; personal presets appear first with a star.
- **Settings** offers 34 themes, six featured cards, a separate saved custom palette, background/text/accent colors, and English or Spanish. The title bar supports dragging and double-click maximization.

Profiles, session and appearance live in presets-v1.json, profile-v1.json and appearance-v1.json under `$XDG_CONFIG_HOME/timbryx` or `~/.config/timbryx`. Existing ten-band arrays remain compatible.

## System tray

With a StatusNotifierItem host such as KDE Plasma, **×** closes the mixer window while the audio engine keeps running. Click the tray icon or choose **Show SoundAven** to reopen it. The menu also enables or disables effects without stopping playback, toggles **Bypass** and offers **Quit** to stop the engine and exit. Restore the physical output before quitting if necessary. Save the session to preserve edits across process restarts.

Hover over **×** to check the current behavior. Without a tray, closing the window exits. If the tray host goes offline while the mixer is hidden, SoundAven requests a new window.

## Optional standalone service

You can already close the mixer and keep processing using the tray. Use the following mode for a separate headless process.

```sh
cargo run --locked -- --devices
cargo run --locked -- --service
cargo run --locked -- --settings
```

Pass a PipeWire node name after --service to choose an output. The service reads saved session changes every 300 ms. Only one engine runs per user. With the service running, open the GUI using --settings to avoid starting a second engine, then return to the mixer and use Remember on launch. Live meters require the GUI engine. The [systemd template](packaging/timbryx.service) is optional.

## Development and verification

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --bins --examples --locked
bash docs/window-test.sh
timeout 20 bash docs/probe.sh
```

The window test needs Xvfb, Openbox, xauth, mcookie, xdotool, xprop and a free display :168. The audio test starts temporary servers and uses D-Bus, PipeWire, WirePlumber, pipewire-pulse, pactl, parec, pacat and Python 3.

To test the tray with a live desktop StatusNotifierWatcher, run `timeout 40 bash docs/wayland-tray-test.sh`. It requires labwc, Xvfb, xauth, mcookie, xdotool, busctl, gdbus, the audio test dependencies and display :174 free. The test briefly registers a real tray icon. The application connects to a private Wayland socket with DISPLAY unset. Xvfb hosts the nested compositor and receives automated pointer input. Audio goes to a virtual monitor.

Run `timeout 55 bash docs/hotplug-test.sh` to test virtual headphone changes and a private PipeWire restart. From an active Plasma Wayland session, `timeout 45 bash docs/kwin-test.sh` opens a real test window, uses temporary KWin scripts scoped to its PID, and checks audio through isolated virtual sinks with the window closed. Both scripts run from the repository root after building.

Development build. Native Linux stereo processing runs at 48 kHz. Windows integration, hardware qualification, sustained latency measurements and distribution are pending. License pending owner confirmation.

## Local Linux packages

See the [packaging guide](packaging/README.md) for RPM, DEB, AppImage and tar.gz builds and their validation limits. The x86-64 compatibility packages target glibc 2.35 or later. The [validation log](docs/status.md) covers Wayland, headphone routing, CPU, RSS and digital latency.
