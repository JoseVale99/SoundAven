# Windows distribution preparation

The real shared-mode endpoint passed three isolated VM test runs. The remaining
production gate is Microsoft hardware certification/signing, followed by an
installer test on a normal Windows 11 x64 installation with default security.
Do not promote the laboratory driver or its certificate.

Microsoft requires an organization enrolled in the Windows Hardware Developer
Program and an associated EV code-signing certificate. WHCP uses the Windows
Hardware Lab Kit (HLK) results and Partner Center submission. Attestation is not
WHQL certification; do not represent it as such. Use the certification route
applicable to public distribution. See:

- https://learn.microsoft.com/windows-hardware/drivers/dashboard/hardware-program-register
- https://learn.microsoft.com/windows-hardware/drivers/dashboard/driver-signing-reqs
- https://learn.microsoft.com/windows-hardware/drivers/dashboard/driver-signing-offerings
- https://learn.microsoft.com/windows-hardware/drivers/dashboard/create-a-new-hardware-submission

## Staging after Microsoft returns the signed package

Use the exact Microsoft-returned INF/SYS/CAT together. The staging command
verifies the Microsoft hardware signer, trusted signature, kernel signing
policy and INF/SYS catalog membership; the laboratory certificate is rejected.
It intentionally fails closed if SignTool or production signing is unavailable.

```powershell
.\packaging\windows\stage-release.ps1 -DriverDirectory C:\signed\SoundAven -Application .\target\release\timbryx.exe -Version 1.0.0 -Destination C:\build\SoundAven-1.0.0-x64 -SignTool C:\SDK\signtool.exe
```

This creates only a staging folder containing the executable, signed driver,
licenses and hash manifest, not a deployable installer. Do not publish it.
Installer acceptance checklist: create the single branded root device, install
using Windows PnP, verify the endpoint is started and correctly identified,
rollback only newly created device/package on failure, preserve the previous
system default and profiles, direct the user to Sound settings for opt-in
routing, provide safe uninstall/recovery, and test with a signed production
package on Windows 11 using ordinary security settings. Do not alter microphone,
Secure Boot, test signing, driver-signature checks or certificate stores.

Windows 10 support is not promised (the underlying driver targets Windows 11).

## Session startup

The application supports `--background` (tray-only when the notification area is available), `--register-autostart` and `--unregister-autostart`. The future installer must call the former only from the actual installed binary in the interactive user context on initial installation, honor the user's choice, and unregister on uninstall. The General settings toggle manages the same HKCU Run entry. No administrator rights, system-wide startup task, or driver changes are needed. The code is checked by Windows CI, but a real login and installer test remain required.
