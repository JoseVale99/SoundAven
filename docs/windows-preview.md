# Windows x64 release candidate

Status: release candidate tested on Windows 11 x64 in a normal-security VM and a physical PC. Linux continues to use PipeWire and has no Windows driver dependency.

The Windows WASAPI backend uses a dedicated, already-installed virtual **render** endpoint as input, with a distinct physical render endpoint as output. SoundAven's existing Rust DSP receives stereo 48 kHz samples; WASAPI converts the shared-mode formats where supported. It never captures a microphone or the selected physical output and it does not change the Windows default device. The queue is bounded. The optional installer bundles the original signed VB-CABLE package with permission from VB-Audio, preserving its identity and license. It does not bundle the experimental SoundAven laboratory driver or FxSound.

## Installation and routing

1. Download the Windows x64 release candidate from GitHub Releases and verify SHA-256. The original VB-CABLE driver is Microsoft-signed; the SoundAven installer itself is not code-signed.
2. Run the installer and review the VB-Audio notices, optional driver, desktop shortcut and sign-in startup options. Restart if VB-CABLE is newly installed.
3. Choose **CABLE Input (VB-Audio Virtual Cable)** in Windows Sound or your player's output settings. Do not use CABLE In 16ch. Choose your physical speakers or headphones in SoundAven. SoundAven retries initial connection while the driver loads but does not change Windows system defaults.
4. Confirm the spectrum moves and Bypass or a band changes the audio. Before quitting, restore the physical device as Windows output. If Windows remembers a different default after restarting, select the standard CABLE Input again.

The installer includes MIT, third-party runtime notices, and the separate VB-Audio donationware license. Users can support VB-Audio at https://www.vb-cable.com/. See [packaging details](../packaging/windows/README.md).

## Local diagnostics

In PowerShell:
```powershell
$env:Path="$env:USERPROFILE\.cargo\bin;$env:Path"
cargo build --release --locked
.\target\release\timbryx.exe --windows-endpoints
```

- For development diagnostics only, SOUNDAVEN_WINDOWS_SOURCE may override the automatic signed VB-CABLE detection with the exact ID of an isolated virtual endpoint; and choose a separate physical output in SoundAven. Select the virtual endpoint in the player or Windows per-app volume mixer. Do not use an endpoint occupied by another equalizer or a call.
- Power off deactivates effects, not playback. The DSP transitions smoothly to dry audio while the connection stays alive. Power on restores the selected parameters. This temporary state is independent of the saved preset. **Quit** stops the backend; return the player to its physical output before quitting the Windows preview.
- Windows profiles use LOCALAPPDATA/timbryx (XDG_CONFIG_HOME may override this for isolated tests). Windows uses a native tray and the system locale for the initial language.
- The optional hardware test requires SOUNDAVEN_WINDOWS_SOURCE and SOUNDAVEN_WINDOWS_TEST_OUTPUT. It refuses to use a default-role or active virtual endpoint and plays a quiet synthetic tone; it does not change default audio routing. Run cargo test --locked --bin timbryx windows_hardware_preview -- --ignored --nocapture. It validates capture, render success, live gain changes and dry/wet transitions. It cannot establish acoustic continuity across all hardware.

The source virtual endpoint's master level is read on a dedicated control thread. The render thread applies the corresponding decibel attenuation and mute state to its own samples, including in bypass. The selected physical endpoint retains its independent safety/volume setting; no other application's session or device volume is modified. The preliminary hardware verification used existing FxSound at 24% (-21.61 dB), where loopback produced the original test amplitude and the rendered signal correctly respected the master level.
Continuity update: the render/capture event loop waits on both devices, device enumeration runs on a separate control thread, and the audio thread uses Windows MMCSS Audio. An elastic queue has a 20 ms initial prefill, a bounded 60 ms maximum and a small drift correction between independent clocks. In a three-cycle comparison on the same Windows machine and non-default virtual source, the old loop had 864 missing output frames in one cycle; the new loop measured 0 missing of 453120 frames, 0 capture discontinuities and 0 queue drops. The 60-second simulated clock-drift checks also passed. This is not a guarantee across every physical device; music listening tests are still required.
Visual meter: RMS and peak have a 125 ms numeric update interval, a -80 dBFS display floor and a 750 ms release/hold. A missing sample window does not flash a zero reading. The Windows meter samples rendered frames after virtual master-volume attenuation and mute, so it reflects the audio SoundAven sends to the output. The same UI ballistics apply on Linux; the PipeWire audio processing path is unchanged.
Automatic physical output selection reads Windows endpoint form-factor metadata and system roles. A physical default is respected; when the default is virtual, SoundAven remembers the last usable physical endpoint by stable endpoint ID. If that endpoint is unavailable, headphones/headsets, speakers and line-level outputs precede display/digital outputs. HDMI and S/PDIF remain available for deliberate selection. The preference changes only SoundAven's internal route, never the Windows default device.
The experimental driver integration searches the PnP ancestry of each render endpoint for both the hardware ID ROOT\SOUNDAVEN_AUDIO and SoundAvenAudio service. It refuses automatic input if none or more than one is present; the explicit development override remains available for the isolated preview. The driver was built and installed in an isolated Windows 11 guest with a laboratory-only certificate. Three native-endpoint tests passed (see [lab checkpoint](windows-lab-checkpoint.md)); production signing and broader runtime validation are still pending. Existing physical output and system default remain untouched.

The desktop mini player uses native Windows GlobalSystemMediaTransportControls (Windows 10 1809+), rather than Linux MPRIS. It shows supported application metadata and timeline, favors a currently playing session, and hides if none is available. The Windows media monitor runs on a non-audio worker; no metadata or listening history is recorded. In the development probe the API returned successfully but no active media session was exposed; validate controls with an actual player before a release.
