param(
    [switch]$RewindDemoOnStart
)
$ErrorActionPreference = 'Stop'

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$exe = Join-Path $repoRoot 'target\f6_2b_overlay_probe\release\polydeck-f6-2b-native-overlay-probe.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw "Release executable not found: $exe. Build it with the documented cargo build command first."
}

$runsRoot = Join-Path $repoRoot 'target\f6_2b_overlay_probe\owner-runs'
New-Item -ItemType Directory -Force -Path $runsRoot | Out-Null
$userDataRoot = Join-Path $runsRoot ('run-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $userDataRoot | Out-Null
$trace = Join-Path $userDataRoot 'f6-2b-overlay-runtime.jsonl'

Write-Host 'Launching the synthetic F6.2B prototype with a new disposable WebView2 profile root.'
Write-Host "Root:  $userDataRoot"
Write-Host 'No Polydeck or Microsoft Edge profiles are used.'

$quotedRoot = '"{0}"' -f $userDataRoot
$arguments = @('--user-data-root', $quotedRoot)
if ($RewindDemoOnStart) {
    $arguments += '--rewind-demo-on-start'
    Write-Host 'Starting a real bounded Strong rewind on synthetic column 1.'
}
$process = Start-Process `
    -FilePath $exe `
    -ArgumentList $arguments `
    -WorkingDirectory $repoRoot `
    -PassThru

while (-not $process.HasExited) {
    Start-Sleep -Milliseconds 250
    $process.Refresh()
}

Write-Host "Process exit code: $($process.ExitCode)"
Write-Host "Startup trace: $trace"
if (Test-Path -LiteralPath $trace -PathType Leaf) {
    Get-Content -LiteralPath $trace
} else {
    Write-Warning 'The application did not create its trace. Check the startup error dialog for argument or profile-root details.'
}

if ($process.ExitCode -ne 0) {
    throw "F6.2B exited with code $($process.ExitCode). Keep the run root and send the trace contents for diagnosis."
}
