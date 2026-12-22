# Windows development preview

Status: experimental; **not an independent Windows installer**. Linux continues to use the native PipeWire backend and has no new Windows dependency at runtime.

The Windows WASAPI backend uses a dedicated, already-installed virtual **render** endpoint as input, with a distinct physical render endpoint as output. SoundAven's existing Rust DSP receives stereo 48 kHz samples; WASAPI converts the shared-mode formats where supported. It never captures a microphone or the selected physical output and it does not change the Windows default device. The queue is bounded. Windows system-wide automatic routing and an independently distributable signed virtual endpoint or APO remain release blockers. Do not bundle another application's driver as if it were SoundAven's.

## Local diagnostics

In PowerShell:
```powershell
$env:Path="$env:USERPROFILE\.cargo\bin;$env:Path"
cargo build --release --locked
.\target\release\timbryx.exe --windows-endpoints
```

- For the preview, set SOUNDAVEN_WINDOWS_SOURCE to the exact ID of a dedicated virtual render endpoint listed by the diagnostic, and choose a separate physical output in SoundAven. Select the virtual endpoint in the player or Windows per-app volume mixer. Do not use an endpoint occupied by another equalizer or a call.
- Power off deactivates effects, not playback. The DSP transitions smoothly to dry audio while the connection stays alive. Power on restores the selected parameters. This temporary state is independent of the saved preset. **Quit** stops the backend; return the player to its physical output before quitting the Windows preview.
- Windows profiles use LOCALAPPDATA/timbryx (XDG_CONFIG_HOME may override this for isolated tests). Windows uses a native tray and the system locale for the initial language.
- The optional hardware test requires SOUNDAVEN_WINDOWS_SOURCE and SOUNDAVEN_WINDOWS_TEST_OUTPUT. It refuses to use a default-role or active virtual endpoint and plays a quiet synthetic tone; it does not change default audio routing. Run cargo test --locked --bin timbryx windows_hardware_preview -- --ignored --nocapture. It validates capture, render success, live gain changes and dry/wet transitions. It cannot establish acoustic continuity across all hardware.

The source virtual endpoint's master level is read on a dedicated control thread. The render thread applies the corresponding decibel attenuation and mute state to its own samples, including in bypass. The selected physical endpoint retains its independent safety/volume setting; no other application's session or device volume is modified. The preliminary hardware verification used existing FxSound at 24% (-21.61 dB), where loopback produced the original test amplitude and the rendered signal correctly respected the master level.
Continuity update: the render/capture event loop waits on both devices, device enumeration runs on a separate control thread, and the audio thread uses Windows MMCSS Audio. An elastic queue has a 20 ms initial prefill, a bounded 60 ms maximum and a small drift correction between independent clocks. In a three-cycle comparison on the same Windows machine and non-default virtual source, the old loop had 864 missing output frames in one cycle; the new loop measured 0 missing of 453120 frames, 0 capture discontinuities and 0 queue drops. The 60-second simulated clock-drift checks also passed. This is not a guarantee across every physical device; music listening tests are still required.
Visual meter: RMS and peak have a 125 ms numeric update interval, a -80 dBFS display floor and a 750 ms release/hold. A missing sample window does not flash a zero reading. The Windows meter samples rendered frames after virtual master-volume attenuation and mute, so it reflects the audio SoundAven sends to the output. The same UI ballistics apply on Linux; the PipeWire audio processing path is unchanged.
Automatic physical output selection reads Windows endpoint form-factor metadata and system roles. A physical default is respected; when the default is virtual, SoundAven remembers the last usable physical endpoint by stable endpoint ID. If that endpoint is unavailable, headphones/headsets, speakers and line-level outputs precede display/digital outputs. HDMI and S/PDIF remain available for deliberate selection. The preference changes only SoundAven's internal route, never the Windows default device.
The experimental driver integration searches the PnP ancestry of each render endpoint for both the hardware ID ROOT\SOUNDAVEN_AUDIO and SoundAvenAudio service. It refuses automatic input if none or more than one is present; the explicit development override remains available for the isolated preview. The driver must still be built, installed and tested in a lab; this detection does not establish driver functionality or signing. Existing physical output and system default remain untouched.
