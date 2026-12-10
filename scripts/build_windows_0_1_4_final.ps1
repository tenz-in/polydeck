$ErrorActionPreference = 'Stop'

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$targetDir = Join-Path $repoRoot 'target\windows_0_1_4_final'
$exe = Join-Path $targetDir 'release\polydeck-plus.exe'
$portableRoot = Join-Path $targetDir 'portable'
$archive = Join-Path $targetDir 'PolydeckPlus-0.1.4-win-x64.zip'
$hashFile = Join-Path $targetDir 'SHA256SUMS.txt'

Push-Location $repoRoot
try {
    cargo build --release --locked --offline --target-dir $targetDir --bin polydeck-plus
    if ($LASTEXITCODE -ne 0) { throw "Release executable build failed with exit code $LASTEXITCODE" }
} finally {
    Pop-Location
}

if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw "Release executable is missing: $exe"
}

if (Test-Path -LiteralPath $portableRoot) {
    $resolvedTarget = (Resolve-Path $targetDir).Path.TrimEnd('\') + '\'
    $resolvedPortable = (Resolve-Path $portableRoot).Path
    if (-not $resolvedPortable.StartsWith($resolvedTarget, [System.StringComparison]::OrdinalIgnoreCase)) {
        throw "Refusing to replace a portable directory outside the intended build target: $resolvedPortable"
    }
    Remove-Item -LiteralPath $resolvedPortable -Recurse -Force
}
New-Item -ItemType Directory -Path $portableRoot -Force | Out-Null
$licenses = Join-Path $portableRoot 'licenses'
New-Item -ItemType Directory -Path $licenses -Force | Out-Null

Copy-Item -LiteralPath $exe -Destination (Join-Path $portableRoot 'polydeck-plus.exe')
Copy-Item -LiteralPath (Join-Path $repoRoot 'LICENSE') -Destination $portableRoot
Copy-Item -LiteralPath (Join-Path $repoRoot 'THIRD_PARTY_NOTICES.md') -Destination $portableRoot
Copy-Item -LiteralPath (Join-Path $repoRoot 'resources\licenses\MPL-2.0.txt') -Destination $licenses
Copy-Item -LiteralPath (Join-Path $repoRoot 'resources\filter_lists\NOTICE.md') -Destination (Join-Path $licenses 'filter-lists-NOTICE.md')
Copy-Item -LiteralPath (Join-Path $repoRoot 'docs\evidence\phase_i\RELEASE_NOTES_WINDOWS_0.1.4.md') -Destination (Join-Path $portableRoot 'RELEASE_NOTES.md')
Copy-Item -LiteralPath (Join-Path $repoRoot 'docs\WINDOWS_INSTALLATION_AND_DATA.md') -Destination (Join-Path $portableRoot 'WINDOWS_INSTALLATION_AND_DATA.md')

if (Test-Path -LiteralPath $archive) {
    $resolvedArchive = (Resolve-Path $archive).Path
    $resolvedTarget = (Resolve-Path $targetDir).Path.TrimEnd('\') + '\'
    if (-not $resolvedArchive.StartsWith($resolvedTarget, [System.StringComparison]::OrdinalIgnoreCase)) {
        throw "Refusing to replace an archive outside the intended build target: $resolvedArchive"
    }
    Remove-Item -LiteralPath $resolvedArchive -Force
}
Compress-Archive -Path (Join-Path $portableRoot '*') -DestinationPath $archive -CompressionLevel Optimal

$exeHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $exe).Hash.ToLowerInvariant()
$archiveHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $archive).Hash.ToLowerInvariant()
@(
    "$exeHash  release/polydeck-plus.exe"
    "$archiveHash  PolydeckPlus-0.1.4-win-x64.zip"
) | Set-Content -LiteralPath $hashFile -Encoding ascii

Write-Host "Executable: $exe"
Write-Host "Portable folder: $portableRoot"
Write-Host "Portable archive: $archive"
Write-Host "Checksums: $hashFile"
Get-FileHash -Algorithm SHA256 -LiteralPath $exe, $archive | Format-Table Path, Hash -AutoSize
