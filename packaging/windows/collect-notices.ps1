[CmdletBinding()]
param([Parameter(Mandatory)][string]$Destination,[string]$Target = 'x86_64-pc-windows-gnu')
$ErrorActionPreference = 'Stop'
if ($Target -notin @('x86_64-pc-windows-gnu','x86_64-pc-windows-msvc')) { throw 'Unsupported Windows build target' }
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$destinationPath = (Resolve-Path -LiteralPath $Destination).Path
Push-Location $root
try {
    $meta = cargo metadata --locked --offline --format-version 1 --filter-platform $Target | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed' }
    $nodes = @{}; foreach ($node in $meta.resolve.nodes) { $nodes[$node.id] = $node }
    $app = @($meta.packages | Where-Object name -eq 'timbryx')
    if ($app.Count -ne 1) { throw 'Missing application package metadata' }
    $queue = [Collections.Generic.Queue[string]]::new(); $seen = [Collections.Generic.HashSet[string]]::new()
    $queue.Enqueue($app[0].id)
    while ($queue.Count) {
        $id = $queue.Dequeue(); if (-not $seen.Add($id)) { continue }
        foreach ($dep in $nodes[$id].deps) {
            if ($dep.dep_kinds | Where-Object { $null -eq $_.kind }) { $queue.Enqueue($dep.pkg) }
        }
    }
    $notices = [Text.StringBuilder]::new()
    [void]$notices.AppendLine('SoundAven - third-party runtime dependency notices')
    foreach ($pkg in ($meta.packages | Where-Object { $seen.Contains($_.id) } | Sort-Object name,version)) {
        if (-not $pkg.source -and $pkg.name -ne 'softbuffer') { continue }
        [void]$notices.AppendLine("`n$($pkg.name) $($pkg.version) | $($pkg.license) | $($pkg.repository)")
        $files = @(Get-ChildItem -LiteralPath (Split-Path $pkg.manifest_path) -File | Where-Object Name -match '^(LICENSE|LICENCE|COPYING|NOTICE|COPYRIGHT|UNLICENSE)')
        if ($files.Count -eq 0) {
            $family = switch -Regex ($pkg.name) { '^iced' {'iced'; break}; '^lyon' {'lyon'; break}; '^hexf-parse$' {'hexf'; break}; default {$pkg.name} }
            $supplement = Join-Path $root "packaging\licenses\$family"
            if (-not (Test-Path -LiteralPath $supplement)) { throw "Missing third-party license notice: $($pkg.name)" }
            $files = @(Get-ChildItem -LiteralPath $supplement -File)
        }
        foreach ($file in $files) {
            [void]$notices.AppendLine($file.Name)
            [void]$notices.AppendLine([IO.File]::ReadAllText($file.FullName))
        }
    }
    [void]$notices.AppendLine('Supplementary notice sources:')
    [void]$notices.AppendLine([IO.File]::ReadAllText((Join-Path $root 'packaging\licenses\README.md')))
    [IO.File]::WriteAllText((Join-Path $destinationPath 'THIRD-PARTY-NOTICES.txt'), $notices.ToString())
    $sysroot = rustc --print sysroot
    if ($LASTEXITCODE -ne 0) { throw 'Rust runtime notice directory unavailable' }
    $docs = Join-Path $sysroot 'share\doc\rust'
    $runtime = Join-Path $destinationPath 'RUST-RUNTIME-NOTICES'
    New-Item -ItemType Directory -Path $runtime | Out-Null
    Copy-Item -LiteralPath (Join-Path $docs 'COPYRIGHT-library.html') -Destination $runtime
    Copy-Item -LiteralPath (Join-Path $docs 'licenses') -Destination $runtime -Recurse
} finally { Pop-Location }