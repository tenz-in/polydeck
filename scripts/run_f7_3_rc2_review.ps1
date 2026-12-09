param(
    [Parameter(Mandatory = $false)]
    [ValidateRange(1, 8)]
    [int]$InitialColumns = 4
)

$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$exe = Join-Path $repoRoot 'target\f7_3_rc2\release\polydeck-plus.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw 'F7.3 RC.2 executable not found. Build it with: .\scripts\build_f7_3_rc2.ps1'
}

$runId = [guid]::NewGuid().ToString('N')
$runRoot = Join-Path $repoRoot ("target\f7_3_rc2\review-runs\run-{0}" -f $runId)
$configRoot = Join-Path $runRoot 'config'
$profileRoot = Join-Path $runRoot 'profiles'
$rssCacheRoot = Join-Path $runRoot 'rss-cache'
$diagnosticsRoot = Join-Path $runRoot 'diagnostics'
foreach ($root in @($configRoot, $profileRoot, $rssCacheRoot, $diagnosticsRoot)) {
    New-Item -ItemType Directory -Path $root -Force | Out-Null
}

$columns = @(
    for ($index = 1; $index -le $InitialColumns; $index++) {
        @{
            id = "review-column-$index"
            title = "Synthetic fixture $index/8"
            url = 'https://tauri.localhost/site-probe.html'
            width = 1.0 / $InitialColumns
            profileId = 'generic'
            kind = 'website'
            refreshMinutes = $null
            filterPolicy = 'inherit'
        }
    }
)
$config = @{
    formatVersion = 5
    theme = 'system'
    toolbarVisible = $true
    filtering = @{
        blockAds = $false
        blockTrackers = $false
        autoUpdateFilterLists = $false
        siteExceptions = @()
    }
    workspaces = @(@{
        id = 'workspace-rc2-review'
        name = 'RC.2 Synthetic Review'
        columns = $columns
        selectedId = 'review-column-1'
        horizontalViewport = @{
            anchorColumnId = $null
            intraColumnFraction = 0.0
        }
    })
    activeWorkspaceId = 'workspace-rc2-review'
}
$json = $config | ConvertTo-Json -Depth 8
$configPath = Join-Path $configRoot 'workspaces.json'
[System.IO.File]::WriteAllText($configPath, $json, [System.Text.UTF8Encoding]::new($false))

Write-Host "Polydeck+ 0.1.0-rc.2 normal-mode disposable run: $runId"
Write-Host "Executable: $exe"
Write-Host "Synthetic columns: $InitialColumns of 8"
Write-Host "Disposable config/profile/cache/diagnostics root: $runRoot"
Write-Host 'This run does not enable the F4 review-mode flag. LOCALAPPDATA and normal profiles remain unchanged.'
Write-Host 'Configuration is pre-seeded only under the fresh disposable review root. Close the app normally.'

& $exe `
    --phase-c-native-views $InitialColumns `
    --phase-d-test-config-root $configRoot `
    --phase-d-test-profile-root $profileRoot `
    --phase-d-test-rss-cache-root $rssCacheRoot `
    --phase-d-test-diagnostics-root $diagnosticsRoot

if ($LASTEXITCODE -ne 0) {
    throw "Polydeck+ RC.2 review run exited with code $LASTEXITCODE. Diagnostics: $diagnosticsRoot"
}
