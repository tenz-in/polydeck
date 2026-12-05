param(
    [int]$SettledSeconds = 10,
    [int]$SampleSeconds = 30,
    [switch]$KeepWindows
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$app = Join-Path $root 'target\debug\polydeck-plus.exe'
$edge = 'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe'
$fixture = [uri]::new((Resolve-Path (Join-Path $root 'web\site-probe.html')).Path).AbsoluteUri
$results = Join-Path $root 'docs\evidence\phase-c-benchmark.csv'
$output = [System.Collections.Generic.List[object]]::new()

function Get-NewProcesses([datetime]$Since, [string[]]$Names) {
    Get-Process -ErrorAction SilentlyContinue | Where-Object {
        $_.ProcessName -in $Names -and $_.StartTime -ge $Since
    }
}

function Measure-Run([string]$Label, [datetime]$Since, [string[]]$Names, [int[]]$OwnedIds, [bool]$LeaveOpen = $false) {
    Start-Sleep -Seconds $SettledSeconds
    Start-Sleep -Seconds $SampleSeconds
    $last = @(Get-NewProcesses $Since $Names)
    $mem = ($last | Measure-Object PrivateMemorySize64 -Sum).Sum
    $elapsed = [double]$SampleSeconds
    $output.Add([pscustomobject]@{
        scenario = $Label
        settled_seconds = $SettledSeconds
        sample_seconds = $SampleSeconds
        process_count = $last.Count
        sampled_pids = (($last.Id | Sort-Object -Unique) -join ';')
        private_bytes = [long]$mem
        attribution = 'Processes of target executable family started after isolated launch; parent tree cannot be queried in this host.'
    })
    if ($OwnedIds.Count -gt 0 -and !$LeaveOpen) {
        Stop-Process -Id $OwnedIds -Force -ErrorAction SilentlyContinue
    }
}

if (!(Test-Path $app) -or !(Test-Path $edge)) { throw 'Build the app and verify the Edge executable path first.' }
New-Item -ItemType Directory -Force -Path (Split-Path $results) | Out-Null

# Four native app children are simultaneously visible in the default spike layout.
$since = Get-Date
$process = Start-Process -FilePath $app -PassThru
Measure-Run 'Polydeck-4-native-views' $since @('polydeck-plus','msedgewebview2') @($process.Id)

# Edge gets the same packaged fixture document in four ordinary tabs.
$profile = Join-Path $root 'target\phase-c\edge-tabs-profile'
$since = Get-Date
$edgeProc = Start-Process -FilePath $edge -ArgumentList @("--user-data-dir=$profile",'--no-first-run','--new-window',$fixture,$fixture,$fixture,$fixture) -PassThru
$owned = @((Get-NewProcesses $since @('msedge')).Id)
Measure-Run 'Edge-4-ordinary-tabs' $since @('msedge') $owned

# Separate Edge profiles guarantee four independent positioned windows rather than
# forwarding repeated --new-window requests to one running Edge instance.
$since = Get-Date
$owned = [System.Collections.Generic.List[int]]::new()
for ($index = 0; $index -lt 4; $index++) {
    $position = @('0,0','960,0','0,540','960,540')[$index]
    $profile = Join-Path $root "target\phase-c\edge-window-profile-$index"
    $proc = Start-Process -FilePath $edge -ArgumentList @("--user-data-dir=$profile",'--no-first-run','--new-window',"--window-position=$position",'--window-size=960,540',$fixture) -PassThru
    $owned.Add($proc.Id)
    Start-Sleep -Milliseconds 300
}
$owned.AddRange([int[]]@((Get-NewProcesses $since @('msedge')).Id))
Measure-Run 'Edge-4-visible-windows' $since @('msedge') @($owned | Sort-Object -Unique) ([bool]$KeepWindows)

$output | Export-Csv -NoTypeInformation -Encoding utf8 -Path $results
$output | Format-Table -AutoSize
