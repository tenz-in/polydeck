param(
    [ValidateSet('dynamic', 'nested', 'static')]
    [string]$FixtureMode = 'dynamic',
    [string]$RunId
)

$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$exe = Join-Path $repoRoot 'target\f6_3_review\release\polydeck-plus.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw "Release executable not found. Build it with: cargo build --release --offline --target-dir target/f6_3_review --bin polydeck-plus"
}

if ([string]::IsNullOrWhiteSpace($RunId)) {
    $RunId = [guid]::NewGuid().ToString('N')
}
if ($RunId -notmatch '^[0-9a-fA-F]{32}$') {
    throw 'RunId must be a 32-character hexadecimal identifier.'
}

$runRoot = Join-Path $repoRoot ("target\f6_3_review\runs\run-{0}" -f $RunId.ToLowerInvariant())
$configRoot = Join-Path $runRoot 'config'
$profileRoot = Join-Path $runRoot 'profiles'
$rssRoot = Join-Path $runRoot 'rss-cache'
$diagnosticsRoot = Join-Path $runRoot 'diagnostics'
foreach ($directory in @($configRoot, $profileRoot, $rssRoot, $diagnosticsRoot)) {
    New-Item -ItemType Directory -Path $directory -Force | Out-Null
}

Write-Host "F6.3 synthetic review run: $RunId"
Write-Host "Fixture mode: $FixtureMode"
Write-Host "Executable: $exe"
Write-Host "Fresh disposable roots: $runRoot"
Write-Host "Rewind diagnostics: $diagnosticsRoot\feed-rewind.log"
Write-Host 'Starts with two editable local fixture columns. No live website or existing browser profile is used.'

$arguments = @(
    '--phase-f4-review-mode',
    '--phase-f6-rewind-fixture', $FixtureMode,
    '--phase-d-test-config-root', "`"$configRoot`"",
    '--phase-d-test-profile-root', "`"$profileRoot`"",
    '--phase-d-test-rss-cache-root', "`"$rssRoot`"",
    '--phase-d-test-diagnostics-root', "`"$diagnosticsRoot`"",
    '--phase-d1-window-width', '1200'
)
$process = Start-Process -FilePath $exe -ArgumentList $arguments -WorkingDirectory $repoRoot -PassThru
Write-Host "Application PID: $($process.Id)"
Wait-Process -Id $process.Id
$process.Refresh()
Write-Host "Application exit code: $($process.ExitCode)"
if (Test-Path -LiteralPath (Join-Path $diagnosticsRoot 'feed-rewind.log')) {
    Get-Content -LiteralPath (Join-Path $diagnosticsRoot 'feed-rewind.log')
}
