param(
    [Parameter(Mandatory = $false)]
    [string]$RunId
)

$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$exe = Join-Path $repoRoot 'target\f5_2a_build\release\polydeck-plus.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw "F5.2A review executable not found. Build it with: cargo build --release --offline --target-dir target/f5_2a_build --bin polydeck-plus"
}
if ([string]::IsNullOrWhiteSpace($RunId)) {
    $RunId = [guid]::NewGuid().ToString('N')
}
if ($RunId -notmatch '^[0-9a-fA-F]{32}$') {
    throw 'RunId must be a 32-character hexadecimal value.'
}

$runRoot = Join-Path $repoRoot ("target\f5_2a_review\run-{0}" -f $RunId.ToLowerInvariant())
$roots = @{
    Config = Join-Path $runRoot 'config'
    Profiles = Join-Path $runRoot 'profiles'
    RssCache = Join-Path $runRoot 'rss-cache'
    Diagnostics = Join-Path $runRoot 'diagnostics'
}
foreach ($root in $roots.Values) {
    New-Item -ItemType Directory -Path $root -Force | Out-Null
}

Write-Host "F5.2A disposable review run: $RunId"
Write-Host "Executable: $exe"
Write-Host "Disposable root: $runRoot"
Write-Host 'This run uses separate config/profile/cache/diagnostic roots. LOCALAPPDATA is unchanged.'
Write-Host 'For the controlled native request check, add http://127.0.0.1:49173/fixture.html as a Website column.'

& $exe `
    --phase-f4-review-mode `
    --phase-d-test-config-root $roots.Config `
    --phase-d-test-profile-root $roots.Profiles `
    --phase-d-test-rss-cache-root $roots.RssCache `
    --phase-d-test-diagnostics-root $roots.Diagnostics `
    --phase-d1-window-width 1200

if ($LASTEXITCODE -ne 0) {
    throw "Polydeck+ review process exited with code $LASTEXITCODE"
}
