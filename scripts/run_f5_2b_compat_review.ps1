param(
    [Parameter(Mandatory = $false)]
    [switch]$FilteringEnabled,
    [Parameter(Mandatory = $false)]
    [switch]$LocalFixtures,
    [Parameter(Mandatory = $false)]
    [string]$RunId
)

$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$exe = Join-Path $repoRoot 'target\f5_2b_review_build\release\polydeck-plus.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw 'Build first: cargo build --release --offline --target-dir target/f5_2b_review_build --bin polydeck-plus'
}
if ([string]::IsNullOrWhiteSpace($RunId)) { $RunId = [guid]::NewGuid().ToString('N') }
if ($RunId -notmatch '^[0-9a-fA-F]{32}$') { throw 'RunId must be a 32-character hexadecimal value.' }

$runRoot = Join-Path $repoRoot ("target\f5_2b_review\run-{0}" -f $RunId.ToLowerInvariant())
$roots = @{
    Config = Join-Path $runRoot 'config'
    Profiles = Join-Path $runRoot 'profiles'
    RssCache = Join-Path $runRoot 'rss-cache'
    Diagnostics = Join-Path $runRoot 'diagnostics'
}
foreach ($root in $roots.Values) {
    if (Test-Path -LiteralPath $root) { throw "Review root already exists: $root" }
    New-Item -ItemType Directory -Path $root -Force | Out-Null
}

$sites = if ($LocalFixtures) {
    @(
        @{ id = 'local-fixture-1'; title = 'Local fixture 1'; url = 'https://tauri.localhost/site-probe.html' }
        @{ id = 'local-fixture-2'; title = 'Local fixture 2'; url = 'https://tauri.localhost/site-probe.html' }
    )
} else {
    @(
        @{ id = 'public-news'; title = 'News — Guardian'; url = 'https://www.theguardian.com/international' }
        @{ id = 'public-ad-supported'; title = 'News — The Verge'; url = 'https://www.theverge.com/' }
        @{ id = 'public-reddit'; title = 'Reddit — Popular'; url = 'https://www.reddit.com/r/popular/' }
        @{ id = 'public-bluesky'; title = 'Bluesky — Public profile'; url = 'https://bsky.app/profile/bsky.app' }
        @{ id = 'public-dynamic'; title = 'Generic — EasyList repository'; url = 'https://github.com/easylist/easylist' }
    )
}
$width = 1.0 / $sites.Count
$columns = @($sites | ForEach-Object {
    [ordered]@{
        id = $_.id
        title = $_.title
        url = $_.url
        width = $width
        profileId = 'generic'
        kind = 'website'
        refreshMinutes = $null
        filterPolicy = 'inherit'
    }
})
$filtering = [ordered]@{
    blockAds = [bool]$FilteringEnabled
    blockTrackers = [bool]$FilteringEnabled
    siteExceptions = @()
}
$configuration = [ordered]@{
    formatVersion = 5
    theme = 'system'
    toolbarVisible = $true
    filtering = $filtering
    workspaces = @([ordered]@{
        id = 'workspace-f5-compat'
        name = if ($FilteringEnabled) { 'F5 compatibility — ON' } else { 'F5 compatibility — OFF' }
        columns = $columns
        selectedId = $sites[0].id
        horizontalViewport = [ordered]@{ anchorColumnId = $null; intraColumnFraction = 0.0 }
    })
    activeWorkspaceId = 'workspace-f5-compat'
}
$manifest = [ordered]@{
    mode = 'editable-eight-column-review'
    effectiveRoots = [ordered]@{
        configuration = $roots.Config
        profiles = $roots.Profiles
        rssCache = $roots.RssCache
        diagnostics = $roots.Diagnostics
    }
}
$utf8NoBom = [System.Text.UTF8Encoding]::new($false)
[System.IO.File]::WriteAllText((Join-Path $roots.Config 'workspaces.json'), ($configuration | ConvertTo-Json -Depth 12), $utf8NoBom)
[System.IO.File]::WriteAllText((Join-Path $roots.Diagnostics 'review-run.json'), ($manifest | ConvertTo-Json -Depth 5), $utf8NoBom)

$filterMode = if ($FilteringEnabled) { 'enabled' } else { 'disabled' }
Write-Host "F5.2B review ($filterMode)"
Write-Host "Executable: $exe"
Write-Host "Disposable root: $runRoot"
Write-Host "Diagnostic root: $($roots.Diagnostics)"
if ($LocalFixtures) { Write-Host 'Two bundled local fixture pages are configured; no external site requests are made.' }
else { Write-Host 'Five unauthenticated public pages are configured in a fresh generic WebView2 profile root.' }
Write-Host 'For public-site review, do not sign in or solve access challenges. Close Polydeck+ normally after checks.'
Write-Host 'LOCALAPPDATA and existing Polydeck/browser profiles are unchanged.'

& $exe `
    --phase-f4-review-mode `
    --phase-d-test-config-root $roots.Config `
    --phase-d-test-profile-root $roots.Profiles `
    --phase-d-test-rss-cache-root $roots.RssCache `
    --phase-d-test-diagnostics-root $roots.Diagnostics `
    --phase-d1-window-width 1200

if ($LASTEXITCODE -ne 0) { throw "Polydeck+ review process exited with code $LASTEXITCODE" }
