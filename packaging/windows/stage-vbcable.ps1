[CmdletBinding()]
param([Parameter(Mandatory)][string]$DriverZip,[Parameter(Mandatory)][string]$Application,[Parameter(Mandatory)][string]$Destination)
$ErrorActionPreference='Stop'
$zip=(Resolve-Path -LiteralPath $DriverZip).Path
if((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne 'BC44E8974191A5A2427D6C979E2DAB08DBB09925F3F435DFA2F0BA3E45B6EB90'){throw 'Unapproved VB-CABLE Pack46 hash'}
$app=(Resolve-Path -LiteralPath $Application).Path
if([IO.Path]::GetExtension($app) -ne '.exe'){throw 'Application must be an exe'}
$target=[IO.Path]::GetFullPath($Destination)
if(Test-Path -LiteralPath $target){throw 'Refusing to overwrite existing staging directory'}
New-Item -ItemType Directory -Path $target | Out-Null
$driver=Join-Path $target 'VB-CABLE'
Expand-Archive -LiteralPath $zip -DestinationPath $driver
$catalog=Join-Path $driver 'vbaudio_cable64_win10.cat'
$s=Get-AuthenticodeSignature -LiteralPath $catalog
if($s.Status -ne 'Valid' -or $s.SignerCertificate.Subject -notmatch 'Microsoft Windows Hardware Compatibility Publisher'){throw 'Invalid production driver catalog'}
$setup=Get-AuthenticodeSignature -LiteralPath (Join-Path $driver 'VBCABLE_Setup_x64.exe')
if($setup.Status -ne 'Valid' -or $setup.SignerCertificate.Subject -notmatch 'VB-Audio|Vincent Burel|BUREL VINCENT'){throw "Unexpected setup signature: $($setup.Status) / $($setup.SignerCertificate.Subject)"}
Copy-Item -LiteralPath $app -Destination (Join-Path $target 'SoundAven.exe')
Copy-Item -LiteralPath (Join-Path $PSScriptRoot '..\..\assets\soundaven.ico') -Destination (Join-Path $target 'SoundAven.ico')
Copy-Item -LiteralPath (Join-Path $PSScriptRoot '..\..\LICENSE') -Destination (Join-Path $target 'LICENSE-APP.txt')
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'VB-CABLE-NOTICE.txt') -Destination (Join-Path $target 'VB-CABLE-NOTICE.txt')
Get-Content -LiteralPath (Join-Path $target 'LICENSE-APP.txt'),(Join-Path $target 'VB-CABLE-NOTICE.txt'),(Join-Path $driver 'readme.txt') | Set-Content -LiteralPath (Join-Path $target 'INSTALL-LICENSES.txt') -Encoding UTF8
& (Join-Path $PSScriptRoot 'collect-notices.ps1') -Destination $target
Write-Output "Prepared verified staging folder: $target; not a public release."