$ErrorActionPreference='Stop'
$dir=Join-Path ([IO.Path]::GetTempPath()) ('soundaven-release-gate-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $dir|Out-Null
try {
  $verifier=Join-Path $PSScriptRoot 'verify-release-driver.ps1'
  $stage=Join-Path $PSScriptRoot 'stage-release.ps1'
  function Assert-Rejected([scriptblock]$Action) {
    $rejected=$false
    try { & $Action } catch { $rejected=$true }
    if(!$rejected){throw 'Release gate accepted an invalid package.'}
  }
  Assert-Rejected { & $verifier -DriverDirectory $dir }
  foreach($name in @('SimpleAudioSample.inf','SoundAvenAudio.sys','soundavenaudio.cat')){ Set-Content -LiteralPath (Join-Path $dir $name) -Value 'not a signed driver' }
  Assert-Rejected { & $verifier -DriverDirectory $dir }
  Set-Content -LiteralPath (Join-Path $dir 'SoundAven-Lab-Only.cer') -Value 'not for distribution'
  Assert-Rejected { & $verifier -DriverDirectory $dir }
  $output=Join-Path $dir 'output'
  Assert-Rejected { & $stage -DriverDirectory $dir -Application (Join-Path $dir 'SoundAven.exe') -Version 1.0.0 -Destination $output }
  if(Test-Path -LiteralPath $output){throw 'Rejected driver produced an output directory.'}
  Write-Output 'Release gate rejects missing, unsigned and lab packages without staging output.'
} finally {
  $absolute=(Resolve-Path -LiteralPath $dir).Path
  $temp=[IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')+'\'
  if($absolute.StartsWith($temp,[StringComparison]::OrdinalIgnoreCase) -and (Split-Path -Leaf $absolute) -match '^soundaven-release-gate-[a-f0-9]{32}$') {Remove-Item -LiteralPath $absolute -Recurse -Force}
}
