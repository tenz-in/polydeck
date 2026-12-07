param(
    [Parameter(Mandatory = $false)]
    [string]$RunId
)

$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$exe = Join-Path $repoRoot 'target\f4_2e_review_build\release\polydeck-plus.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw "F4.2E review executable not found. Build it with: cargo build --release --offline --target-dir target/f4_2e_review_build --bin polydeck-plus"
}

$resume = -not [string]::IsNullOrWhiteSpace($RunId)
if ($resume -and $RunId -notmatch '^[0-9a-fA-F]{32}$') {
    throw 'RunId must be the 32-character identifier printed by the previous review launch.'
}
if (-not $resume) {
    $RunId = [guid]::NewGuid().ToString('N')
}

$runRoot = Join-Path $repoRoot ("target\f4_2d_review\run-{0}" -f $RunId.ToLowerInvariant())
$configRoot = Join-Path $runRoot 'config'
$profileRoot = Join-Path $runRoot 'profiles'
$rssRoot = Join-Path $runRoot 'rss-cache'
$diagnosticsRoot = Join-Path $runRoot 'diagnostics'
$manifest = Join-Path $diagnosticsRoot 'review-run.json'
if ($resume -and -not (Test-Path -LiteralPath $manifest -PathType Leaf)) {
    throw 'No matching review-run manifest exists. Start a fresh review with no RunId.'
}

foreach ($directory in @($configRoot, $profileRoot, $rssRoot, $diagnosticsRoot)) {
    New-Item -ItemType Directory -Path $directory -Force | Out-Null
}

Write-Host "F4.2E run ID: $RunId"
Write-Host "Runtime log: $diagnosticsRoot\horizontal-interaction.jsonl"
Write-Host 'All configuration and WebView2 profiles are disposable and isolated under target. LOCALAPPDATA is unchanged.'

& $exe `
    --phase-f4-review-mode `
    --phase-d-test-config-root $configRoot `
    --phase-d-test-profile-root $profileRoot `
    --phase-d-test-rss-cache-root $rssRoot `
    --phase-d-test-diagnostics-root $diagnosticsRoot `
    --phase-d1-window-width 1200

if ($LASTEXITCODE -ne 0) {
    throw "Polydeck+ F4.2E review exited with code $LASTEXITCODE"
}
