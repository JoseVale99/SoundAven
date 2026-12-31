<p align="center">
  <img src="assets/timbryx.svg" width="84" alt="SoundAven logo">
</p>

<h1 align="center">SoundAven</h1>

<p align="center">
  A native stereo equalizer for Linux and Windows built with Rust and Iced.
</p>

<p align="center">
  <a href="https://github.com/JoseVale99/SoundAven/releases">Releases</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#website">Website</a> ·
  <a href="README.es.md" lang="es">Español</a> ·
  <a href="LICENSE">MIT License</a>
</p>

![SoundAven mixer with a 31-band curve and integrated analyzer](docs/mixer.png)

*Desktop interface rendered with a synthetic test signal.*

Adjust the sound of your Linux or Windows desktop, save a profile for each output and switch between headphones and speakers without rebuilding your settings. SoundAven processes stereo audio at 48 kHz and can keep playing from the system tray.

| Feature | What you can do |
| --- | --- |
| Equalizer | Edit 10, 15 or 31 bands and compare the result with Bypass. |
| Monitoring | Watch the processed spectrum and see when the peak limiter engages. |
| Profiles | Recall settings by output and share profiles as JSON. |
| Appearance | Start with SoundAven in orange and graphite, choose from [35 themes](docs/appearance.png) or create a custom palette. |
| Languages | Switch between English and Spanish in the desktop app and on the website. |

## Quick start

[Windows x64 release candidate and setup guide](docs/windows-preview.md).

### Download for Linux

Download the Linux x86-64 release candidate from the [SoundAven website](https://soundaven.dev.ar/). It is a pre-release validated on Fedora 43, Ubuntu 22.04 and Debian 12. The [cross-platform release](https://github.com/JoseVale99/SoundAven/releases/tag/v0.1.0-rc3) also provides the Windows x64 installer with the original signed VB-CABLE driver. Linux packages retain their validated rc2 build identifiers.

| Linux x86-64 | Package |
| --- | --- |
| Debian or Ubuntu | `.deb` |
| Fedora | `.rpm` |
| Portable installation | `.AppImage` or `.tar.gz` |

The desktop session needs PipeWire, WirePlumber and `pw-dump`. Automatic player routing also uses `pipewire-pulse` and `pactl`. See the [packaging guide](packaging/README.md) for requirements and verification steps.

> SoundAven was formerly called Timbryx. The executable, service and audio node still use `timbryx` to preserve existing profiles and routes.

### Download for Windows

Download the Windows x64 release candidate from [GitHub Releases](https://github.com/JoseVale99/SoundAven/releases). The installer optionally installs VB-CABLE, provided by VB-Audio under its own donationware license, and offers an optional desktop shortcut and sign-in startup. The driver is Microsoft-signed; the application installer does not have its own code-signing certificate yet. Windows 11 x64 was tested. Restart Windows if the driver is installed, choose **CABLE Input** (not CABLE In 16ch) as the Windows or player's output, then select your physical headphones or speakers in SoundAven. Restore your physical Windows output when closing SoundAven. See the [Windows guide](docs/windows-preview.md).

SoundAven's own source is MIT-licensed; VB-CABLE and third-party dependencies retain their respective licenses and notices. Support VB-Audio at [vb-cable.com](https://www.vb-cable.com/).

### Build from source

Install stable Rust, Cargo, a C compiler, pkg-config and PipeWire headers (`pipewire-devel` on Fedora or `libpipewire-0.3-dev` on Debian and Ubuntu). Run this command from the repository root.

```sh
cargo run --release --locked
```

1. Turn the volume down. SoundAven activates automatically on normal launch when a physical output is available. Use the output selector to switch devices while running, or the round power button to disable effects while original audio continues.
2. The mixer uses `pactl` (pulseaudio-utils) and pipewire-pulse to connect compatible players on that output at startup and when playback starts. Your system default stays unchanged. Disable automatic connection in Settings before starting the engine to route manually.
3. Watch for **Processing audio** and a moving spectrum. If silent, select SoundAven in the player's output settings. Keep SoundAven's own playback on the physical output. Disable Bypass to hear changes.

## Using SoundAven

### Now playing (Linux/MPRIS)

The mini player below the spectrum shows the title and artist shared by a desktop player over MPRIS. A progress bar appears when the player reports both position and duration. Click or drag the bar to seek when the player allows it. Otherwise, the bar is read-only. Hover over the title for the full text. Previous, play or pause, and next are available when the player supports them. An active player takes priority over paused players. The mini player follows the desktop session, so the track may come from a different output than the one being equalized.

SoundAven listens for changes on the session bus. It does not identify tracks from audio, fetch artwork or save a listening history. Without a supported player sharing a title, the mini player stays hidden.

### Portable and automatic presets

Use Import or Export next to the preset picker to share a versioned SoundAven JSON file. Imports validate every setting and use a new name if a preset already exists; they never apply automatically to your live mix. Choose a saved preset and use **Use profile for this output** to recall it when that device is routed again. The explicitly remembered session takes precedence when starting the app. Pausing or restarting the engine on the same physical output preserves the current EQ. Automatic presets apply only to actual subsequent output changes, and unsaved edits take precedence. The output dropdown can pin an available device while the engine runs, or choose Auto to follow the default routing policy. The spectrum indicates actual peak limiter intervention; reduce preamp if it appears repeatedly.

### Headphone switching

While the engine runs, a newly connected sink identified as headphones takes priority. Disconnecting it can return sound to the originally selected speakers. Select headphones before starting if you want SoundAven to wait for them instead. The virtual input survives output changes. After a PipeWire restart the engine retries automatically, but applications may need routing back to SoundAven.

Detection relies on node names, descriptions and form factors. Some models need manual selection. WirePlumber handles analog jack changes within a single node.

### Shape and save a sound

| Mode | Frequency range | Use |
| --- | --- | --- |
| [10 bands](docs/mode10.png) | 31 Hz to 16 kHz | Broad tonal changes |
| [15 bands](docs/mode15.png) | 25 Hz to 16 kHz | Finer adjustments |
| [31 bands](docs/mixer.png) | 20 Hz to 20 kHz | Third-octave adjustments |

Drag a point up or down within ±12 dB. Right-click to zero it. Switching modes interpolates gains on a logarithmic frequency scale. Save a copy before reducing the band count to preserve narrow adjustments. The curve connects gain settings. Drag across bands for continuous adjustments. The integrated spectrum can be toggled without affecting audio; the separate upper spectrum remains visible.

- **Save as preset** stores the band count, gains, preamp, parametric filter, five effects and bypass. Enter a new name to keep a variation. **Update preset** replaces the named custom entry. Factory names are reserved.
- **Remember on launch** writes the startup state without changing the library. **Undo changes** returns to the last selected or saved settings. Saving a named preset also saves the session. The status line indicates unsaved changes and unavailable actions are disabled. Search the preset selector by name; personal presets appear first with a star.
- **Settings** has a left navigation sidebar for themes and general preferences. Choose from 35 themes; gallery selection and language changes apply and save immediately. Create or edit a separate personal palette when needed. The title-bar mark follows the theme accent; the native icon stays fixed. The title bar supports dragging and double-click maximization.

Profiles, session and appearance live in presets-v1.json, profile-v1.json and appearance-v1.json under `$XDG_CONFIG_HOME/timbryx` or `~/.config/timbryx`. Existing ten-band arrays remain compatible.

### Start with your session

The DEB and RPM install an XDG autostart launcher that starts SoundAven in the system tray at desktop sign-in. For the AppImage and portable Linux archive, first run the application from a permanent location. Use **Settings → General → Start SoundAven when I sign in** to disable or re-enable startup. A second graphical launch reveals the running mixer rather than creating a second audio engine. The last saved session is used. Do not enable the separate headless systemd service at the same time. Windows uses the same background mode and a per-user registry startup entry, registered by the installer and verified on Windows 11.

### System tray

With a StatusNotifierItem host such as KDE Plasma, **×** closes the mixer window while the audio engine keeps running. Click the tray icon or choose **Show SoundAven** to reopen it. The menu also enables or disables effects without stopping playback, toggles **Bypass** and offers **Quit** to stop the engine and exit. Restore the physical output before quitting if necessary. Save the session to preserve edits across process restarts.

Hover over **×** to check the current behavior. Without a tray, closing the window exits. If the tray host goes offline while the mixer is hidden, SoundAven requests a new window.

### Optional standalone service

You can already close the mixer and keep processing using the tray. Use the following mode for a separate headless process.

```sh
cargo run --locked -- --devices
cargo run --locked -- --service
cargo run --locked -- --settings
```

Pass a PipeWire node name after --service to choose an output. The service reads saved session changes every 300 ms. Only one engine runs per user. With the service running, open the GUI using --settings to avoid starting a second engine, then return to the mixer and use Remember on launch. Live meters require the GUI engine. The [systemd template](packaging/timbryx.service) is optional.

## Website

The [website](web/) uses TypeScript, Vite and Canvas. It follows the browser language and system theme on first visit, then remembers the visitor's preferences. Select **Explore themes** below the demo to browse the desktop palettes. The selected palette and simulated playback controls affect only the preview. The build reads the palettes from `src/look.rs`.

Use Node.js 22.12 or later in the Node 22 series and npm.

```sh
cd web
npm ci
npm run dev
```

Run `npm run build` to type-check the site and generate `web/dist`. Run `npm run preview` to inspect the build locally.

The website detects the visitor's desktop platform, links to public GitHub release assets and displays GitHub download counts. Artifact SHA-256 checksums and the AppImage runtime source companion are available in the release. Legacy Linux download URLs redirect to the same verified packages.

Local development previews may include verified local packages; production builds do not publish arbitrary local files. The deploy job only stages the explicitly approved manifest assets.

## Development and verification

Read the [contribution guide](CONTRIBUTING.md) and [validation log](docs/status.md). Report vulnerabilities using the [security policy](SECURITY.md).

### Workspace checks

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

### Linux packaging

The [packaging guide](packaging/README.md) covers compatibility builds targeting glibc 2.35 or later. Windows 11 x64 has been validated; broader hardware qualification and sustained latency measurements remain pending.

## License and third-party notices

SoundAven is distributed under the [MIT License](LICENSE). Third-party components retain their own terms.

| Component | License or notices |
| --- | --- |
| SoundAven desktop app, DSP and website | [MIT](LICENSE) |
| Vendored Softbuffer | [MIT](vendor/softbuffer/LICENSE-MIT) or [Apache 2.0](vendor/softbuffer/LICENSE-APACHE) |
| Manrope web font | [SIL Open Font License 1.1](web/public/Manrope-OFL.txt) |

Run `python3 packaging/notices.py` with a populated Cargo cache to collect notices for the locked Linux dependency graph.
