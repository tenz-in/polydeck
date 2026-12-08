param(
    [Parameter(Mandatory = $false)]
    [string]$RunId
)

$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$exe = Join-Path $repoRoot 'target\f4_3_review_build\release\polydeck-plus.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw "F4.3 review executable not found. Build it with: cargo build --release --offline --target-dir target/f4_3_review_build --bin polydeck-plus"
}

$resume = -not [string]::IsNullOrWhiteSpace($RunId)
if ($resume -and $RunId -notmatch '^[0-9a-fA-F]{32}$') {
    throw 'RunId must be the 32-character identifier printed by the previous review launch.'
}
if (-not $resume) {
    $RunId = [guid]::NewGuid().ToString('N')
}

$runRoot = Join-Path $repoRoot ("target\f4_3_review\run-{0}" -f $RunId.ToLowerInvariant())
$roots = @{
    Config = Join-Path $runRoot 'config'
    Profiles = Join-Path $runRoot 'profiles'
    RssCache = Join-Path $runRoot 'rss-cache'
    Diagnostics = Join-Path $runRoot 'diagnostics'
}
$manifest = Join-Path $roots.Diagnostics 'review-run.json'
if ($resume -and -not (Test-Path -LiteralPath $manifest -PathType Leaf)) {
    throw 'No matching F4.3 review-run manifest exists. Start a fresh review without RunId.'
}

foreach ($root in $roots.Values) {
    New-Item -ItemType Directory -Path $root -Force | Out-Null
}

Write-Host "F4.3 disposable run: $RunId"
Write-Host "Executable: $exe"
Write-Host "Horizontal trace: $($roots.Diagnostics)\horizontal-interaction.jsonl"
Write-Host 'Review starts with two synthetic columns and permits edits up to eight.'
Write-Host 'Configuration, profiles, cache, and diagnostics are disposable under target. LOCALAPPDATA is unchanged.'

& $exe `
    --phase-f4-review-mode `
    --phase-d-test-config-root $roots.Config `
    --phase-d-test-profile-root $roots.Profiles `
    --phase-d-test-rss-cache-root $roots.RssCache `
    --phase-d-test-diagnostics-root $roots.Diagnostics `
    --phase-d1-window-width 1200

if ($LASTEXITCODE -ne 0) {
    throw "Polydeck+ F4.3 review exited with code $LASTEXITCODE"
}
