$ErrorActionPreference = 'Stop'

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$targetDir = Join-Path $repoRoot 'target\windows_j5_diagnostic'
$exe = Join-Path $targetDir 'release\polydeck-plus.exe'
$package = Join-Path $targetDir 'PolydeckPlus-Windows-J5-Wheel-Diagnostic.zip'
$notes = Join-Path $repoRoot 'docs\evidence\j5\WHEEL_DIAGNOSTIC_TEST.md'
$findings = Join-Path $repoRoot 'docs\evidence\j5\INITIAL_FINDINGS.md'

Push-Location $repoRoot
try {
    cargo build --release --locked --offline --target-dir $targetDir --bin polydeck-plus
    if ($LASTEXITCODE -ne 0) { throw "Diagnostic executable build failed with exit code $LASTEXITCODE" }
} finally {
    Pop-Location
}

if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Missing executable: $exe" }
$staging = Join-Path $targetDir 'package'
if (Test-Path -LiteralPath $staging) {
    $targetPrefix = (Resolve-Path $targetDir).Path.TrimEnd('\') + '\'
    $resolvedStaging = (Resolve-Path $staging).Path
    if (-not $resolvedStaging.StartsWith($targetPrefix, [System.StringComparison]::OrdinalIgnoreCase)) {
        throw "Refusing to replace package outside target: $resolvedStaging"
    }
    Remove-Item -LiteralPath $resolvedStaging -Recurse -Force
}
New-Item -ItemType Directory -Path $staging -Force | Out-Null
Copy-Item -LiteralPath $exe -Destination (Join-Path $staging 'polydeck-plus.exe')
Copy-Item -LiteralPath $notes -Destination (Join-Path $staging 'WHEEL_DIAGNOSTIC_TEST.md')
Copy-Item -LiteralPath $findings -Destination (Join-Path $staging 'INITIAL_FINDINGS.md')
Copy-Item -LiteralPath (Join-Path $repoRoot 'LICENSE') -Destination $staging
Copy-Item -LiteralPath (Join-Path $repoRoot 'THIRD_PARTY_NOTICES.md') -Destination $staging
if (Test-Path -LiteralPath $package) { Remove-Item -LiteralPath $package -Force }
Compress-Archive -Path (Join-Path $staging '*') -DestinationPath $package -CompressionLevel Optimal
$hashes = Join-Path $targetDir 'SHA256SUMS.txt'
@(
    "$( (Get-FileHash -Algorithm SHA256 -LiteralPath $exe).Hash.ToLowerInvariant() )  release/polydeck-plus.exe"
    "$( (Get-FileHash -Algorithm SHA256 -LiteralPath $package).Hash.ToLowerInvariant() )  PolydeckPlus-Windows-J5-Wheel-Diagnostic.zip"
) | Set-Content -LiteralPath $hashes -Encoding ascii
Write-Host "Diagnostic executable: $exe"
Write-Host "Diagnostic package: $package"
Write-Host "Checksums: $hashes"

