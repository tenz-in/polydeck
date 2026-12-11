$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$exe = Join-Path $repoRoot 'target\windows_j5_diagnostic\release\polydeck-plus.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw "Build the diagnostic executable first: $exe"
}
$log = Join-Path $env:TEMP 'PolydeckPlus-wheel-input.log'
if (Test-Path -LiteralPath $log) { Remove-Item -LiteralPath $log -Force }
$old = $env:POLYDECK_WHEEL_DIAGNOSTICS
try {
    $env:POLYDECK_WHEEL_DIAGNOSTICS = '1'
    $process = Start-Process -FilePath $exe -WorkingDirectory (Split-Path $exe) -PassThru
} finally {
    if ($null -eq $old) { Remove-Item Env:POLYDECK_WHEEL_DIAGNOSTICS -ErrorAction SilentlyContinue }
    else { $env:POLYDECK_WHEEL_DIAGNOSTICS = $old }
}
Write-Host "Started diagnostic Polydeck+ process $($process.Id)."
Write-Host "After testing, close the app and read: $log"
Write-Host 'The diagnostic app uses the normal Polydeck+ profile and settings. The log contains native wheel routing metadata only.'

