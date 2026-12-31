#define AppName "SoundAven"
#ifndef AppVersion
  #define AppVersion "0.1.0-rc2"
#endif
#ifndef StageDir
  #error "StageDir must refer to the verified staging directory"
#endif
[Setup]
AppId=SoundAvenDesktop
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=SoundAven
DefaultDirName={autopf}\SoundAven
DefaultGroupName=SoundAven
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
MinVersion=10.0
PrivilegesRequired=admin
OutputBaseFilename=SoundAven-{#AppVersion}-Windows-x64
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
SetupIconFile={#StageDir}\SoundAven.ico
UninstallDisplayIcon={app}\SoundAven.exe
LicenseFile={#StageDir}\INSTALL-LICENSES.txt
InfoBeforeFile={#StageDir}\VB-CABLE-NOTICE.txt
[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
[CustomMessages]
english.VBCable=Install VB-CABLE by VB-Audio (optional audio driver; donationware)
spanish.VBCable=Instalar VB-CABLE de VB-Audio (controlador opcional; donationware)
english.Autostart=Run SoundAven in the background at sign-in
spanish.Autostart=Iniciar SoundAven en segundo plano al iniciar sesión
english.DriverFailed=VB-CABLE installation failed. SoundAven is installed, but system audio processing requires the driver. Open the official installer or visit www.vb-cable.com.
spanish.DriverFailed=No se instaló VB-CABLE. SoundAven está instalado, pero requiere el controlador para procesar el audio del sistema. Abre el instalador oficial o visita www.vb-cable.com.
english.DriverRestart=VB-CABLE was installed. Restart Windows before using SoundAven.
spanish.DriverRestart=Se instaló VB-CABLE. Reinicia Windows antes de utilizar SoundAven.
english.RemoveCable=SoundAven installed VB-CABLE. Other programs might use it now. Remove VB-CABLE too? A restart is required.
spanish.RemoveCable=SoundAven instaló VB-CABLE. Otros programas podrían usarlo ahora. ¿Eliminar también VB-CABLE? Es necesario reiniciar.
[Tasks]
Name: "vbcable"; Description: "{cm:VBCable}"
Name: "autostart"; Description: "{cm:Autostart}"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
[Files]
Source: "{#StageDir}\SoundAven.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\LICENSE-APP.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\RUST-RUNTIME-NOTICES\*"; DestDir: "{app}\RUST-RUNTIME-NOTICES"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#StageDir}\VB-CABLE-NOTICE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\VB-CABLE\*"; DestDir: "{app}\VB-CABLE"; Flags: ignoreversion recursesubdirs createallsubdirs
[Icons]
Name: "{group}\SoundAven"; Filename: "{app}\SoundAven.exe"; IconFilename: "{app}\SoundAven.exe"
Name: "{commondesktop}\SoundAven"; Filename: "{app}\SoundAven.exe"; IconFilename: "{app}\SoundAven.exe"; Tasks: desktopicon
Name: "{group}\VB-Audio - VB-CABLE website"; Filename: "https://www.vb-cable.com"
Name: "{group}\VB-CABLE official setup"; Filename: "{app}\VB-CABLE\VBCABLE_Setup_x64.exe"
[Run]
Filename: "{app}\SoundAven.exe"; Parameters: "--register-autostart"; Tasks: autostart; Flags: runasoriginaluser runhidden waituntilterminated
[UninstallRun]
Filename: "{app}\SoundAven.exe"; Parameters: "--unregister-autostart"; RunOnceId: "RemoveSessionStartup"; Flags: runhidden waituntilterminated
[Code]
var
  DriverRestart: Boolean;

// Verify the actual active render endpoint by PnP identity, not a stale service key.
function CableState: Integer;
var
  Code, I: Integer;
  Output: TExecOutput;
begin
  Result := -1;
  if not ExecAndCaptureOutput(ExpandConstant('{app}\SoundAven.exe'),
    '--windows-endpoints', ExpandConstant('{app}'), SW_HIDE,
    ewWaitUntilTerminated, Code, Output) then exit;
  if (Code <> 0) or Output.Error then exit;
  Result := 0;
  for I := 0 to GetArrayLength(Output.StdOut)-1 do begin
    if (Pos('VB-CABLE | ', Output.StdOut[I]) = 1) or
      (Pos('DEFAULT VB-CABLE | ', Output.StdOut[I]) = 1) then begin
      Result := 1;
      exit;
    end;
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Code, State: Integer;
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('vbcable') then begin
    State := CableState;
    Log(Format('VB-CABLE endpoint detection: %d', [State]));
    if State = 1 then exit;
    if State < 0 then begin
      MsgBox(CustomMessage('DriverFailed'), mbError, MB_OK);
      exit;
    end;
    if Exec(ExpandConstant('{app}\VB-CABLE\VBCABLE_Setup_x64.exe'),
      '-h -i -H', ExpandConstant('{app}\VB-CABLE'), SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0) then begin
      RegWriteDWordValue(HKLM, 'Software\SoundAven', 'InstalledVBCable', 1);
      DriverRestart := True;
      Log('VB-CABLE installed: restart required');
      if not WizardSilent then MsgBox(CustomMessage('DriverRestart'), mbInformation, MB_OK);
    end else
      MsgBox(CustomMessage('DriverFailed'), mbError, MB_OK);
  end;
end;

function NeedRestart: Boolean;
begin
  Result := DriverRestart;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Owned: Cardinal;
  Code: Integer;
begin
  if (CurUninstallStep = usUninstall) and
    RegQueryDWordValue(HKLM, 'Software\SoundAven', 'InstalledVBCable', Owned) and
    (Owned = 1) and (CableState = 1) then begin
    if MsgBox(CustomMessage('RemoveCable'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then begin
      if Exec(ExpandConstant('{app}\VB-CABLE\VBCABLE_Setup_x64.exe'),
        '-h -u -H', ExpandConstant('{app}\VB-CABLE'), SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0) then
        DriverRestart := True;
    end;
    RegDeleteValue(HKLM, 'Software\SoundAven', 'InstalledVBCable');
  end;
end;

function UninstallNeedRestart: Boolean;
begin
  Result := DriverRestart;
end;