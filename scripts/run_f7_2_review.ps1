param(
    [Parameter(Mandatory = $false)]
    [ValidateRange(1, 8)]
    [int]$InitialColumns = 2
)

$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$exe = Join-Path $repoRoot 'target\f7_2_rc\release\polydeck-plus.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw 'F7.2 review executable not found. Build it with: cargo build --release --locked --offline --target-dir target/f7_2_rc --bin polydeck-plus'
}

$runId = [guid]::NewGuid().ToString('N')
$runRoot = Join-Path $repoRoot ("target\f7_2_rc\review-runs\run-{0}" -f $runId)
$configRoot = Join-Path $runRoot 'config'
$profileRoot = Join-Path $runRoot 'profiles'
$rssCacheRoot = Join-Path $runRoot 'rss-cache'
$diagnosticsRoot = Join-Path $runRoot 'diagnostics'
foreach ($root in @($configRoot, $profileRoot, $rssCacheRoot, $diagnosticsRoot)) {
    New-Item -ItemType Directory -Path $root -Force | Out-Null
}

Write-Host "Polydeck+ 0.1.0-rc.1 disposable review run: $runId"
Write-Host "Executable: $exe"
Write-Host "Synthetic fixture columns: $InitialColumns"
Write-Host "Run data and diagnostics: $runRoot"
Write-Host 'Fresh config and WebView2 profile roots are used. LOCALAPPDATA is unchanged.'
Write-Host 'Close the review window normally. Run data is retained for inspection.'

& $exe `
    --phase-f4-review-mode `
    --phase-f7-review-columns $InitialColumns `
    --phase-d-test-config-root $configRoot `
    --phase-d-test-profile-root $profileRoot `
    --phase-d-test-rss-cache-root $rssCacheRoot `
    --phase-d-test-diagnostics-root $diagnosticsRoot

if ($LASTEXITCODE -ne 0) {
    throw "Polydeck+ review run exited with code $LASTEXITCODE. Diagnostics: $diagnosticsRoot"
}
