param(
    [Parameter(Mandatory = $false)]
    [ValidateRange(1024, 65535)]
    [int]$Port = 49173,
    [Parameter(Mandatory = $false)]
    [string]$RunId
)

$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$exe = Join-Path $repoRoot 'target\f5_2a_build\release\polydeck-plus.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw 'Build the review executable first: cargo build --release --offline --target-dir target/f5_2a_build --bin polydeck-plus'
}
if ([string]::IsNullOrWhiteSpace($RunId)) {
    $RunId = [guid]::NewGuid().ToString('N')
}
if ($RunId -notmatch '^[0-9a-fA-F]{32}$') {
    throw 'RunId must be a 32-character hexadecimal value.'
}

$runRoot = Join-Path $repoRoot ("target\f5_2a_review\run-{0}" -f $RunId.ToLowerInvariant())
$roots = @{
    Config = Join-Path $runRoot 'config'
    Profiles = Join-Path $runRoot 'profiles'
    RssCache = Join-Path $runRoot 'rss-cache'
    Diagnostics = Join-Path $runRoot 'diagnostics'
}
foreach ($root in $roots.Values) {
    if (Test-Path -LiteralPath $root) {
        throw "Review root already exists; choose a new RunId: $root"
    }
    New-Item -ItemType Directory -Path $root -Force | Out-Null
}

$configuration = [ordered]@{
    formatVersion = 5
    theme = 'system'
    toolbarVisible = $true
    filtering = [ordered]@{
        blockAds = $true
        blockTrackers = $true
        siteExceptions = @()
    }
    workspaces = @(
        [ordered]@{
            id = 'workspace-f5-review'
            name = 'F5 Loopback'
            columns = @(
                [ordered]@{
                    id = 'review-column-1'
                    title = 'Loopback filter fixture'
                    url = "http://127.0.0.1:$Port/fixture.html"
                    width = 1.0
                    profileId = 'generic'
                    kind = 'website'
                    refreshMinutes = $null
                    filterPolicy = 'inherit'
                }
            )
            selectedId = 'review-column-1'
            horizontalViewport = [ordered]@{ anchorColumnId = $null; intraColumnFraction = 0.0 }
        }
    )
    activeWorkspaceId = 'workspace-f5-review'
}
$utf8NoBom = [System.Text.UTF8Encoding]::new($false)
$configurationJson = $configuration | ConvertTo-Json -Depth 12
[System.IO.File]::WriteAllText((Join-Path $roots.Config 'workspaces.json'), $configurationJson, $utf8NoBom)

$manifest = [ordered]@{
    mode = 'editable-eight-column-review'
    effectiveRoots = [ordered]@{
        configuration = $roots.Config
        profiles = $roots.Profiles
        rssCache = $roots.RssCache
        diagnostics = $roots.Diagnostics
    }
}
$manifestJson = $manifest | ConvertTo-Json -Depth 5
[System.IO.File]::WriteAllText((Join-Path $roots.Diagnostics 'review-run.json'), $manifestJson, $utf8NoBom)

Write-Host "Loopback review root: $runRoot"
Write-Host "Target: http://127.0.0.1:$Port/fixture.html"
Write-Host 'This test enables both lists in a fresh disposable configuration and generic browser profile.'
Write-Host 'Start scripts/f5_2a_loopback_fixture.ps1 on the same port in another PowerShell window first.'
Write-Host 'LOCALAPPDATA and persistent Polydeck+ profiles are not changed.'

& $exe `
    --phase-f4-review-mode `
    --phase-d-test-config-root $roots.Config `
    --phase-d-test-profile-root $roots.Profiles `
    --phase-d-test-rss-cache-root $roots.RssCache `
    --phase-d-test-diagnostics-root $roots.Diagnostics `
    --phase-d1-window-width 1200

if ($LASTEXITCODE -ne 0) {
    throw "Polydeck+ review process exited with code $LASTEXITCODE"
}
