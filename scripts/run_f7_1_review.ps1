param(
    [Parameter(Mandatory = $false)]
    [ValidateRange(1, 8)]
    [int]$InitialColumns = 2
)

$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$exe = Join-Path $repoRoot 'target\f7_1_review\release\polydeck-plus.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw 'F7.1 review executable not found. Build it with: cargo build --release --offline --target-dir target/f7_1_review --bin polydeck-plus'
}

$runId = [guid]::NewGuid().ToString('N')
$runRoot = Join-Path $repoRoot ("target\f7_1_review\runs\run-{0}" -f $runId)
$roots = @{
    Config = Join-Path $runRoot 'config'
    Profiles = Join-Path $runRoot 'profiles'
    RssCache = Join-Path $runRoot 'rss-cache'
    Diagnostics = Join-Path $runRoot 'diagnostics'
}
foreach ($root in $roots.Values) {
    New-Item -ItemType Directory -Path $root -Force | Out-Null
}

Write-Host "F7.1 disposable review run: $runId"
Write-Host "Executable: $exe"
Write-Host "Configured synthetic website columns: $InitialColumns"
Write-Host "Diagnostics: $($roots.Diagnostics)"
Write-Host 'All columns use the bundled local fixture and a fresh generic profile. LOCALAPPDATA is unchanged.'
Write-Host 'Close the Polydeck+ review window normally when finished.'

& $exe `
    --phase-f4-review-mode `
    --phase-f7-review-columns $InitialColumns `
    --phase-d-test-config-root $roots.Config `
    --phase-d-test-profile-root $roots.Profiles `
    --phase-d-test-rss-cache-root $roots.RssCache `
    --phase-d-test-diagnostics-root $roots.Diagnostics

if ($LASTEXITCODE -ne 0) {
    throw "Polydeck+ F7.1 review exited with code $LASTEXITCODE"
}
