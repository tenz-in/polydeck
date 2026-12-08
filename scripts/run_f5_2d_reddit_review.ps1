param(
    [switch]$BlockAds,
    [string]$RunId
)

$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$exe = Join-Path $repoRoot 'target\f5_3_review_build\release\polydeck-plus.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw 'Build first: cargo build --release --offline --target-dir target/f5_3_review_build --bin polydeck-plus'
}
if ([string]::IsNullOrWhiteSpace($RunId)) { $RunId = [guid]::NewGuid().ToString('N') }
if ($RunId -notmatch '^[0-9a-fA-F]{32}$') { throw 'RunId must be a 32-character hexadecimal value.' }

$mode = if ($BlockAds) { 'ads-css-enabled' } else { 'ads-css-disabled-baseline' }
$runRoot = Join-Path $repoRoot ("target\f5_2d_reddit_review\{0}\run-{1}" -f $mode, $RunId.ToLowerInvariant())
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

$configuration = [ordered]@{
    formatVersion = 5
    theme = 'system'
    toolbarVisible = $true
    filtering = [ordered]@{
        blockAds = [bool]$BlockAds
        blockTrackers = $false
        siteExceptions = @()
    }
    workspaces = @([ordered]@{
        id = 'workspace-f5-2d-reddit-review'
        name = if ($BlockAds) { 'F5.2D Reddit — Block Ads on' } else { 'F5.2D Reddit — CSS disabled baseline' }
        columns = @([ordered]@{
            id = 'reddit-public-review'
            title = 'Reddit public review'
            url = 'https://www.reddit.com/r/popular/'
            width = 1.0
            profileId = 'generic'
            kind = 'website'
            refreshMinutes = $null
            filterPolicy = 'inherit'
        })
        selectedId = 'reddit-public-review'
        horizontalViewport = [ordered]@{ anchorColumnId = $null; intraColumnFraction = 0.0 }
    })
    activeWorkspaceId = 'workspace-f5-2d-reddit-review'
}
$manifest = [ordered]@{
    # The application validates the shared review-root binding against this
    # stable protocol name. Keep the test purpose separate from that value.
    mode = 'editable-eight-column-review'
    reviewPurpose = $mode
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

Write-Host "Polydeck+ F5.2D controlled Reddit review ($mode)"
Write-Host "Executable: $exe"
Write-Host "Disposable root: $runRoot"
Write-Host "Diagnostics: $($roots.Diagnostics)"
Write-Host 'One unauthenticated public Reddit page is configured in a fresh profile root.'
Write-Host 'Do not sign in, solve access challenges, or interact with posts. Close Polydeck+ normally.'
Write-Host 'LOCALAPPDATA, the default Edge profile, and existing Polydeck profiles are unchanged.'

& $exe `
    --phase-f4-review-mode `
    --phase-d-test-config-root $roots.Config `
    --phase-d-test-profile-root $roots.Profiles `
    --phase-d-test-rss-cache-root $roots.RssCache `
    --phase-d-test-diagnostics-root $roots.Diagnostics `
    --phase-d1-window-width 1200

if ($LASTEXITCODE -ne 0) { throw "Polydeck+ review process exited with code $LASTEXITCODE" }
