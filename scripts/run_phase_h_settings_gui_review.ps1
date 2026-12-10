param(
    [string]$RunId,
    [switch]$Wait,
    [switch]$Debug,
    [ValidateSet('0.1.3', '0.1.4')][string]$WindowsVersion = '0.1.3',
    [ValidateSet('light', 'dark', 'system')][string]$Theme = 'dark'
)

$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$windowsTarget = 'windows_' + $WindowsVersion.Replace('.', '_')
$targetRoot = Join-Path $repoRoot "target\$windowsTarget"
$exe = if ($Debug) { Join-Path $repoRoot 'target\debug\polydeck-plus.exe' } else { Join-Path $targetRoot 'release\polydeck-plus.exe' }
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Build Windows $WindowsVersion first." }
if ([string]::IsNullOrWhiteSpace($RunId)) { $RunId = [guid]::NewGuid().ToString('N') }
if ($RunId -notmatch '^[0-9a-fA-F]{32}$') { throw 'RunId must be a 32-character hexadecimal value.' }

$runRoot = Join-Path $targetRoot ("gui-review\run-{0}" -f $RunId.ToLowerInvariant())
$roots = @{
    Config = Join-Path $runRoot 'config'
    Profiles = Join-Path $runRoot 'profiles'
    RssCache = Join-Path $runRoot 'rss-cache'
    Diagnostics = Join-Path $runRoot 'diagnostics'
}
foreach ($root in $roots.Values) {
    if (Test-Path -LiteralPath $root) { throw "Refusing to reuse a GUI review root: $root" }
    New-Item -ItemType Directory -Path $root -Force | Out-Null
}

$fixtureUrl = 'https://tauri.localhost/site-probe.html'
$config = [ordered]@{
    formatVersion = 5
    theme = $Theme
    darkenWebsiteContent = $true
    toolbarVisible = $true
    filtering = [ordered]@{ blockAds = $false; blockTrackers = $false; autoUpdateFilterLists = $false; siteExceptions = @() }
    workspaces = @([ordered]@{
        id = 'phase-h-settings'
        name = 'Phase H settings check'
        columns = @([ordered]@{
            id = 'controlled-page'
            title = 'Controlled page'
            url = $fixtureUrl
            width = 1.0
            profileId = 'generic'
            kind = 'website'
            refreshMinutes = $null
            filterPolicy = 'inherit'
        })
        selectedId = 'controlled-page'
        horizontalViewport = [ordered]@{ anchorColumnId = $null; intraColumnFraction = 0.0 }
    })
    activeWorkspaceId = 'phase-h-settings'
}
$manifest = [ordered]@{
    mode = 'editable-eight-column-review'
    reviewPurpose = "phase-h-settings-checkbox-gui;native-titlebar-$Theme"
    effectiveRoots = [ordered]@{
        configuration = $roots.Config
        profiles = $roots.Profiles
        rssCache = $roots.RssCache
        diagnostics = $roots.Diagnostics
    }
}
$utf8NoBom = [System.Text.UTF8Encoding]::new($false)
[System.IO.File]::WriteAllText((Join-Path $roots.Config 'workspaces.json'), ($config | ConvertTo-Json -Depth 10), $utf8NoBom)
[System.IO.File]::WriteAllText((Join-Path $roots.Diagnostics 'review-run.json'), ($manifest | ConvertTo-Json -Depth 5), $utf8NoBom)

$argumentLine = @(
    '--phase-f4-review-mode'
    '--phase-d-test-config-root', ('"' + $roots.Config + '"')
    '--phase-d-test-profile-root', ('"' + $roots.Profiles + '"')
    '--phase-d-test-rss-cache-root', ('"' + $roots.RssCache + '"')
    '--phase-d-test-diagnostics-root', ('"' + $roots.Diagnostics + '"')
) -join ' '
if ($Wait) {
    Push-Location $repoRoot
    try {
        & $exe --phase-f4-review-mode `
            --phase-d-test-config-root $roots.Config `
            --phase-d-test-profile-root $roots.Profiles `
            --phase-d-test-rss-cache-root $roots.RssCache `
            --phase-d-test-diagnostics-root $roots.Diagnostics
        Write-Host "Windows $WindowsVersion review exited with code $LASTEXITCODE."
    } finally { Pop-Location }
} else {
    $process = Start-Process -FilePath $exe -ArgumentList $argumentLine -WorkingDirectory $repoRoot -PassThru `
        -RedirectStandardOutput (Join-Path $roots.Diagnostics 'startup.stdout.log') `
        -RedirectStandardError (Join-Path $roots.Diagnostics 'startup.stderr.log')
Write-Host "Windows $WindowsVersion settings review started (PID $($process.Id))."
}
Write-Host "Disposable settings and WebView roots: $runRoot"
Write-Host 'The controlled local fixture is unauthenticated. No existing application profile is opened.'
