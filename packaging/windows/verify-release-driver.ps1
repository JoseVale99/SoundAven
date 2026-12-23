[CmdletBinding()]
param([Parameter(Mandatory)][string]$DriverDirectory,[string]$SignTool)
$ErrorActionPreference='Stop'
$root=(Resolve-Path -LiteralPath $DriverDirectory).Path
$inf=Join-Path $root 'SimpleAudioSample.inf'
$sys=Join-Path $root 'SoundAvenAudio.sys'
$cat=Join-Path $root 'soundavenaudio.cat'
foreach($file in @($inf,$sys,$cat)) { if(!(Test-Path -LiteralPath $file -PathType Leaf)){throw "Missing release driver file: $file"} }
if(Get-ChildItem -LiteralPath $root -File | Where-Object {$_.Extension -in '.cer','.pfx','.p12' -or $_.Name -match 'lab.only|vm.test.only'}){throw 'Laboratory certificate or private-key material is not allowed in a release package.'}
$signature=Get-AuthenticodeSignature -LiteralPath $cat
if(!$signature.SignerCertificate -or $signature.SignerCertificate.Subject -notmatch '(?i)(^|,\s*)CN=Microsoft Windows Hardware Compatibility Publisher(,|$)' -or $signature.Status -ne 'Valid') {throw 'Production Microsoft hardware signature required; lab/self-signed packages are rejected.'}
$contents=Get-Content -LiteralPath $inf -Raw
if($contents -notmatch '(?im)^\s*CatalogFile\s*=\s*SoundAvenAudio\.cat\s*$' -or $contents -notmatch '(?i)ROOT\\SOUNDAVEN_AUDIO' -or $contents -notmatch '(?im)^\s*AddService\s*=\s*SoundAvenAudio\s*,' -or $contents -match '(?im)^\s*AddInterface\s*=.*KSCATEGORY_CAPTURE'){throw 'Unexpected driver identity or capture interface.'}
if(!$SignTool){$cmd=Get-Command signtool.exe -ErrorAction SilentlyContinue;if($cmd){$SignTool=$cmd.Source}}
if(!$SignTool){throw 'Windows SDK SignTool is required to verify kernel policy and catalog membership.'}
& $SignTool verify /kp /v $cat
if($LASTEXITCODE -ne 0){throw 'Kernel-policy catalog signature verification failed.'}
foreach($file in @($inf,$sys)){
  & $SignTool verify /kp /v /c $cat $file
  if($LASTEXITCODE -ne 0){throw "Driver file is not verified by the Microsoft catalog: $file"}
}
Write-Output 'Release driver signature, catalog membership and identity verified.'
