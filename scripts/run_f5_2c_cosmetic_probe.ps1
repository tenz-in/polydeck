param(
  [switch]$DisableCosmeticCss
)

$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$exe = Join-Path $repoRoot 'target\f5_2c_cosmetic_build\release\polydeck-f5-2c-cosmetic-probe.exe'

if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
  throw "Build the isolated probe first: cargo build --release --offline --manifest-path spikes/f5_2c/Cargo.toml --target-dir target/f5_2c_cosmetic_build"
}

Set-Location -LiteralPath $repoRoot
if ($DisableCosmeticCss) {
  & $exe --disable-css
} else {
  & $exe
}
exit $LASTEXITCODE
