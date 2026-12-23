# Windows isolated lab checkpoint - 2026-12-22

- Source branch feature/windows-wasapi, commit d2a5fb9.
- App: 45 tests passed, latest Windows/Linux Checks green. Existing preview
  real-device validation: 451680 frames through three cycles, no missing
  frames, no capture discontinuities/queue drops; volume and bypass passed.
- Driver: WDK build, INF and API validation successful. Unsigned lab artifact
  run 50982761961. Ephemeral test-signed package run 50985063815 succeeded;
  verified ZIP SHA256 287fe08c78b7fe905fd8dedfa4d8e1a4e95e9b5d7dc442b8161ccc3c27d46998.
  The public laboratory certificate thumbprint is
  475ABF5EC938C30C891B4D3104045B37939642C8; the SYS and CAT signer matches.
  **This is not Microsoft distribution signing, and the driver was never
  installed on the host.**
- Windows 11 Enterprise Evaluation 26H2 ISO authenticated against Microsoft's
  published SHA256. Created an isolated VirtualBox 7.2.24 guest, 6 GB RAM,
  dynamically allocated 64 GB disk, no network, no clipboard/sharing or mic;
  output uses a null host audio backend.
- Guest repeatedly stalled before desktop/Guest Additions. Initial install
  wrote around 18 GB; 2-vCPU alternate boot froze in EFI. 1-vCPU boot reached
  installer prompt and first-run setup, with the installation DVD ejected,
  then black screen and AHCI request reset. No device functionality can be
  claimed from this run. Host Secure Boot, VBS, Hyper-V and audio untouched.
- Prefer a Windows test guest via KVM on Fedora or another dedicated Windows
  lab; keep test trust limited to that guest. Obtain actual sound endpoint
  identity, demonstrate genuine shared-loopback audio, measure master
  volume/mute only once and ensure dry/wet continuity, exit/disconnect/recovery
  before a production-signed driver and installer. Microsoft EV/Hardware Dev
  Center requirements remain; no public release.


## Successful follow-up - 2026-12-23 UTC

- Combined Fedora changes and the Windows native media integration in
  `feature/windows-wasapi`; the app and native test source at `9293fd9`.
  GitHub Linux/Windows Checks passed for `2ad0abd` and `ff6ce44`.
- Recovered the existing isolated Windows 11 guest and installed Guest
  Additions. Preserved an offline clean snapshot, then trusted only the
  verified ephemeral lab signing certificate inside the guest and rebooted it.
  No driver, certificate or boot-setting change was made on the physical host.
- PnP added the package as `oem4.inf` and installed `ROOT\SOUNDAVEN_AUDIO\0000`.
  SoundAvenAudio service was RUNNING; Windows exposed `Speakers (SoundAven
  Audio Enhancer)` as Started, alongside the existing physical guest HDA
  speaker and microphone. No additional microphone endpoint was registered.
- `--windows-endpoints` identified the native endpoint by PnP identity with
  no development source override. The physical guest HDA remained default.
- Ran `native_endpoint_carries_two_independent_streams` three times with
  the actual installed driver; all passed (23.29, 23.35, 23.29 seconds).
  Distinct 523 Hz and 997 Hz tones were rendered from independent sessions;
  source and physical-output loopback measurements showed silence, each
  individual tone, and both simultaneously in the intended stereo channels.
  The test verified master -6 dB attenuation applied once, mute, -12 dB DSP,
  dry bypass and effect re-enable, stream removal, final silence, and restored
  initial endpoint levels. No Boom/FxSound dependency or recorded user audio.
- This validates the native route in one isolated guest with synthetic audio;
  long-session/physical-device testing, default-role selection and recovery,
  production Microsoft signing, installer validation and release remain open.
  The temporary certificate is not a production signature.
