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

