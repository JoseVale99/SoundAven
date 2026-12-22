# Experimental SoundAven playback endpoint (Windows)

**Build-only experiment. Not a signed driver or installer. Never deploy on a production machine.**

This patch is against Microsoft's Windows-driver-samples commit
`bc620750290b6bd463a8168ade5e54255ab9cac7`, audio/simpleaudiosample.
Upstream is Microsoft Public License (MS-PL); its notices and license are
preserved, with LICENSE-MS-PL supplied here. The Rust application is separate.

Unlike SysVAD's simulated hardware loopback, SimpleAudioSample's speaker has
only a shared-mode render pin and topology bridge. Windows documents that
WASAPI supplies the actual audio-engine mix in software when a render device
has no hardware loopback pin. We use that existing path instead of a custom
capture pin. The patch registers only a branded root playback device
(ROOT\\SOUNDAVEN_AUDIO), a separate SoundAvenAudio service, SYS and catalog.
It removes the sample capture endpoint and the registry override which could
enable writing playback audio to disk. No recording is needed or permitted.
It does not advertise DRM trust.

The pinned upstream WDK/SDK NuGet versions and VS 2026 runner build a
development artifact only. The CI job does not install a driver, change
system defaults, or sign with distribution credentials.

**Release gates:** verify actual shared-mode loopback of a known varying
signal in an isolated Windows VM; verify there is no new capture device and
no audio files written; verify endpoint identity, master attenuation and
mute (avoid double attenuation), dry/wet transitions, sleep/resume, disconnect,
multiple source apps, and restoration on app exit/crash. Exclusive/protected
playback is not guaranteed. Current upstream INF targets Windows 11 build
22000+, so Windows 10 support is not established. Driver signing, hardware
testing, installer rollback and owner authorization are necessary before
distribution. No host security settings should be changed.

References:
- https://learn.microsoft.com/en-us/samples/microsoft/windows-driver-samples/simple-audio-sample-device-driver/
- https://learn.microsoft.com/en-us/windows/win32/coreaudio/loopback-recording
- https://learn.microsoft.com/en-us/windows-hardware/drivers/install-the-wdk-using-nuget

