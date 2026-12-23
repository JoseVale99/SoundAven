[CmdletBinding()]
param([Parameter(Mandatory)][string]$DriverDirectory,[Parameter(Mandatory)][string]$Application,[Parameter(Mandatory)][string]$Version,[Parameter(Mandatory)][string]$Destination,[string]$SignTool)
$ErrorActionPreference='Stop'
if($Version -notmatch '^\d+\.\d+\.\d+(-[a-zA-Z0-9.-]+)?$'){throw 'Supply the approved release version.'}
& (Join-Path $PSScriptRoot 'verify-release-driver.ps1') -DriverDirectory $DriverDirectory -SignTool $SignTool
$app=(Resolve-Path -LiteralPath $Application).Path
if([IO.Path]::GetExtension($app) -ne '.exe'){throw 'Application must be a Windows executable.'}
$repo=(Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$target=[IO.Path]::GetFullPath($Destination)
if(Test-Path -LiteralPath $target){throw 'Refusing to overwrite an existing release staging directory.'}
$driver=(Resolve-Path -LiteralPath $DriverDirectory).Path
New-Item -ItemType Directory -Path $target|Out-Null
New-Item -ItemType Directory -Path (Join-Path $target 'driver')|Out-Null
Copy-Item -LiteralPath $app -Destination (Join-Path $target 'SoundAven.exe')
foreach($name in @('SimpleAudioSample.inf','SoundAvenAudio.sys','soundavenaudio.cat')){Copy-Item -LiteralPath (Join-Path $driver $name) -Destination (Join-Path $target 'driver')}
Copy-Item -LiteralPath (Join-Path $repo 'LICENSE') -Destination (Join-Path $target 'LICENSE-APP.txt')
Copy-Item -LiteralPath (Join-Path $repo 'driver\windows\LICENSE-MS-PL') -Destination (Join-Path $target 'LICENSE-DRIVER.txt')
$files=Get-ChildItem -LiteralPath $target -Recurse -File | Sort-Object FullName
$manifest=[ordered]@{version=$Version;architecture='x64';files=@($files|ForEach-Object {[ordered]@{path=$_.FullName.Substring($target.Length+1).Replace('\','/');sha256=(Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()}})}
$manifest|ConvertTo-Json -Depth 4|Set-Content -LiteralPath (Join-Path $target 'manifest.json') -Encoding UTF8
Write-Output "Verified staging bundle created: $target (not an installer or public release)."
