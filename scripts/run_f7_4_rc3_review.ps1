param(
    [Parameter(Mandatory = $false)]
    [ValidateRange(1, 8)]
    [int]$InitialColumns = 4,
    [switch]$LegacyProfileCatalog
)

$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$exe = Join-Path $repoRoot 'target\f7_4_rc3\release\polydeck-plus.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw 'F7.4 RC.3 executable not found. Build it with: .\scripts\build_f7_4_rc3.ps1'
}

$runId = [guid]::NewGuid().ToString('N')
$runRoot = Join-Path $repoRoot ("target\f7_4_rc3\review-runs\run-{0}" -f $runId)
$configRoot = Join-Path $runRoot 'config'
$profileRoot = Join-Path $runRoot 'profiles'
$rssCacheRoot = Join-Path $runRoot 'rss-cache'
$diagnosticsRoot = Join-Path $runRoot 'diagnostics'
foreach ($root in @($configRoot, $profileRoot, $rssCacheRoot, $diagnosticsRoot)) {
    New-Item -ItemType Directory -Path $root -Force | Out-Null
}

$profileIds = @('generic')
if ($LegacyProfileCatalog) {
    $profileIds = @('shared', 'isolated', 'generic', 'custom-review-1')
}
$columns = @(
    for ($index = 1; $index -le $InitialColumns; $index++) {
        @{
            id = "review-column-$index"
            title = "Synthetic fixture $index/8"
            url = 'https://tauri.localhost/site-probe.html'
            width = 1.0 / $InitialColumns
            profileId = $profileIds[($index - 1) % $profileIds.Count]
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
        id = 'workspace-rc3-review'
        name = 'RC.3 Synthetic Review'
        columns = $columns
        selectedId = 'review-column-1'
        horizontalViewport = @{
            anchorColumnId = $null
            intraColumnFraction = 0.0
        }
    })
    activeWorkspaceId = 'workspace-rc3-review'
}
$json = $config | ConvertTo-Json -Depth 8
$configPath = Join-Path $configRoot 'workspaces.json'
[System.IO.File]::WriteAllText($configPath, $json, [System.Text.UTF8Encoding]::new($false))

if ($LegacyProfileCatalog) {
    $catalog = @{
        formatVersion = 1
        profiles = @(
            @{ id = 'shared'; name = 'Bluesky session' }
            @{ id = 'isolated'; name = 'Reddit session' }
            @{ id = 'generic'; name = 'Generic session' }
            @{ id = 'custom-review-1'; name = 'Photography' }
        )
    } | ConvertTo-Json -Depth 5
    [System.IO.File]::WriteAllText((Join-Path $configRoot 'browser-profiles.json'), $catalog, [System.Text.UTF8Encoding]::new($false))
}

Write-Host "Polydeck+ 0.1.0-rc.3 normal-mode disposable run: $runId"
Write-Host "Executable: $exe"
Write-Host "Synthetic columns: $InitialColumns of 8"
if ($LegacyProfileCatalog) { Write-Host 'Legacy profile migration fixture: shared, isolated, generic, custom-review-1' }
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
    throw "Polydeck+ RC.3 review run exited with code $LASTEXITCODE. Diagnostics: $diagnosticsRoot"
}

$migratedCatalog = Get-Content -LiteralPath (Join-Path $configRoot 'browser-profiles.json') -Raw | ConvertFrom-Json
$savedConfig = Get-Content -LiteralPath $configPath -Raw | ConvertFrom-Json
$savedIds = @($savedConfig.workspaces[0].columns | ForEach-Object { $_.profileId } | Sort-Object -Unique)
$expectedIds = @($columns | ForEach-Object { $_.profileId } | Sort-Object -Unique)
if (Compare-Object $savedIds $expectedIds) {
    throw "The saved profile assignments changed during the review run. Config: $configPath"
}
if (Get-ChildItem -LiteralPath $configRoot -Filter 'workspaces.corrupt-*.json' -ErrorAction SilentlyContinue) {
    throw "The application rejected the pre-seeded workspace configuration. Review run: $runRoot"
}
if ($LegacyProfileCatalog) {
    $default = @($migratedCatalog.profiles | Where-Object { $_.id -eq 'generic' })
    $expectedProfiles = @{
        shared = 'Bluesky session'
        isolated = 'Reddit session'
        'custom-review-1' = 'Photography'
    }
    foreach ($profileId in $expectedProfiles.Keys) {
        $record = @($migratedCatalog.profiles | Where-Object { $_.id -eq $profileId })
        if ($record.Count -ne 1 -or $record[0].name -ne $expectedProfiles[$profileId]) {
            throw "Legacy profile migration did not preserve ID '$profileId' and its display name. Catalog: $($configRoot)\browser-profiles.json"
        }
    }
    $expectedLegacyIds = @('custom-review-1', 'generic', 'isolated', 'shared') | Sort-Object -Unique
    if ($default.Count -ne 1 -or $default[0].name -ne 'Default' -or (Compare-Object $savedIds $expectedLegacyIds)) {
        throw "Legacy profile migration changed assignments or failed to protect the Default identity. Config: $configPath"
    }
    Write-Host 'Legacy catalog migration: PASS (Default, legacy labels, custom ID, and workspace assignments retained).'
} elseif ($migratedCatalog.profiles.Count -ne 1 -or $migratedCatalog.profiles[0].id -ne 'generic' -or $migratedCatalog.profiles[0].name -ne 'Default') {
    throw "Fresh profile catalog did not initialize one Default profile: $($configRoot)\browser-profiles.json"
} else {
    Write-Host 'Fresh profile catalog: PASS (exactly one Default profile).'
}
