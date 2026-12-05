param(
    [int]$SettledSeconds = 8,
    [int]$SampleSeconds = 12,
    [int]$Trials = 3,
    [switch]$SkipEdge
)

$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class PhaseCWindowCheck {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")] public static extern int GetSystemMetrics(int index);
}
'@
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$app = (Resolve-Path (Join-Path $root 'target\debug\polydeck-plus.exe')).Path
$edgeCandidates = @(
    'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe',
    'C:\Program Files\Microsoft\Edge\Application\msedge.exe'
)
$edge = $edgeCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
$fixture = [uri]::new((Resolve-Path (Join-Path $root 'web\site-probe.html')).Path).AbsoluteUri
$evidence = Join-Path $root 'docs\evidence'
$summaryPath = Join-Path $evidence 'phase-c-benchmark.csv'
$rawPath = Join-Path $evidence 'phase-c-benchmark-processes.csv'
$runRows = [System.Collections.Generic.List[object]]::new()
$sampleRows = [System.Collections.Generic.List[object]]::new()
$testRoot = Join-Path $root 'target\phase-c-benchmark'

function Get-ProcessInventory {
    @(Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name, ExecutablePath, CommandLine, CreationDate, WorkingSetSize, PrivatePageCount)
}

function Get-Tree([int[]]$Roots, $Inventory) {
    $ids = [System.Collections.Generic.HashSet[int]]::new()
    foreach ($id in $Roots) { [void]$ids.Add($id) }
    do {
        $changed = $false
        foreach ($process in $Inventory) {
            if ($ids.Contains([int]$process.ParentProcessId) -and $ids.Add([int]$process.ProcessId)) { $changed = $true }
        }
    } while ($changed)
    @($Inventory | Where-Object { $ids.Contains([int]$_.ProcessId) })
}

function Assert-Root([int]$Id, [string]$ExpectedPath, $Inventory) {
    $rootProcess = $Inventory | Where-Object { [int]$_.ProcessId -eq $Id } | Select-Object -First 1
    if (!$rootProcess) { throw "Invalid benchmark: launched PID $Id is no longer running." }
    if ([string]::IsNullOrWhiteSpace($rootProcess.ExecutablePath) -or
        [IO.Path]::GetFullPath($rootProcess.ExecutablePath) -ine [IO.Path]::GetFullPath($ExpectedPath)) {
        throw "Invalid benchmark: PID $Id path '$($rootProcess.ExecutablePath)' did not match '$ExpectedPath'."
    }
}

function Wait-ForEdgeTargets([int]$Port, [int]$Expected) {
    $until = (Get-Date).AddSeconds(40)
    do {
        try {
            $pages = @(Invoke-RestMethod -Uri "http://127.0.0.1:$Port/json/list" -TimeoutSec 2 |
                Where-Object { $_.type -eq 'page' })
            if ($pages.Count -eq $Expected) { return $pages }
        } catch { }
        Start-Sleep -Milliseconds 500
    } while ((Get-Date) -lt $until)
    throw "Invalid Edge benchmark: DevTools did not report exactly $Expected page targets on port $Port."
}

function Start-Polydeck([int]$Views) {
    $owned = Start-Process -FilePath $app -ArgumentList @('--phase-c-visible-views', "$Views") -PassThru
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $until = (Get-Date).AddSeconds(40)
    do {
        Start-Sleep -Milliseconds 250
        $inventory = Get-ProcessInventory
        Assert-Root $owned.Id $app $inventory
        $process = Get-Process -Id $owned.Id -ErrorAction Stop
        $title = $process.MainWindowTitle
        if ($title -match "\[visible=$Views; configured=$Views\]") {
            $timer.Stop()
            return [pscustomobject]@{ Roots = @($owned.Id); LaunchMs = $timer.Elapsed.TotalMilliseconds; Title = $title }
        }
    } while ((Get-Date) -lt $until)
    throw "Invalid Polydeck benchmark: PID $($owned.Id) did not expose a visible window titled for $Views views."
}

function Start-EdgeTabs([int]$Views, [string]$Tag) {
    $profile = Join-Path $testRoot "edge-tabs-$Tag"
    $port = 24000 + (Get-Random -Minimum 1 -Maximum 1000)
    $urls = @(); for ($i = 0; $i -lt $Views; $i++) { $urls += $fixture }
    $arguments = @(
        "--user-data-dir=$profile", "--remote-debugging-port=$port", '--no-first-run', '--no-default-browser-check', '--new-window'
    ) + $urls
    $owned = Start-Process -FilePath $edge -ArgumentList $arguments -PassThru
    $pages = Wait-ForEdgeTargets $port $Views
    $inventory = Get-ProcessInventory; Assert-Root $owned.Id $edge $inventory
    [pscustomobject]@{ Roots = @($owned.Id); LaunchMs = $null; Title = "CDP page targets=$($pages.Count); port=$port"; Port = $port; TargetCount = $pages.Count }
}

function Start-EdgeWindows([int]$Views, [string]$Tag) {
    $roots = [System.Collections.Generic.List[int]]::new()
    $ports = [System.Collections.Generic.List[int]]::new()
    $positions = @('0,0','960,0','0,600','960,600')
    $total = [Diagnostics.Stopwatch]::StartNew()
    for ($i = 0; $i -lt $Views; $i++) {
        $profile = Join-Path $testRoot "edge-window-$Tag-$i"
        $port = 25000 + $i + (Get-Random -Minimum 1 -Maximum 1000)
        $proc = Start-Process -FilePath $edge -ArgumentList @(
            "--user-data-dir=$profile", "--remote-debugging-port=$port", '--no-first-run', '--no-default-browser-check', '--new-window',
            "--window-position=$($positions[$i])", '--window-size=960,600', $fixture
        ) -PassThru
        $roots.Add($proc.Id); $ports.Add($port)
    }
    foreach ($port in $ports) { [void](Wait-ForEdgeTargets $port 1) }
    $inventory = Get-ProcessInventory
    foreach ($id in $roots) { Assert-Root $id $edge $inventory }
    $windows = @()
    foreach ($id in $roots) {
        $handle = [IntPtr](Get-Process -Id $id -ErrorAction Stop).MainWindowHandle
        $rect = New-Object PhaseCWindowCheck+RECT
        if ($handle -eq [IntPtr]::Zero -or !( [PhaseCWindowCheck]::IsWindowVisible($handle)) -or [PhaseCWindowCheck]::IsIconic($handle) -or !( [PhaseCWindowCheck]::GetWindowRect($handle, [ref]$rect))) {
            throw "Invalid Edge window benchmark: PID $id has no visible, unminimized top-level window."
        }
        if (($rect.Right - $rect.Left) -lt 500 -or ($rect.Bottom - $rect.Top) -lt 400) { throw "Invalid Edge window benchmark: PID $id window bounds are too small." }
        $windows += [pscustomobject]@{ pid=$id; handle=$handle.ToInt64(); left=$rect.Left; top=$rect.Top; right=$rect.Right; bottom=$rect.Bottom }
    }
    if ($windows.Count -ne $Views) { throw "Invalid Edge window benchmark: expected $Views visible windows; found $($windows.Count)." }
    $total.Stop()
    $geometry = ($windows | ForEach-Object { "PID $($_.pid):$($_.left),$($_.top)-$($_.right),$($_.bottom)" }) -join '; '
    [pscustomobject]@{ Roots = @($roots); LaunchMs = $total.Elapsed.TotalMilliseconds; Title = "verified visible, unminimized Edge windows=$($windows.Count); CDP pages=1 per window; $geometry"; Ports = @($ports); TargetCount = $Views; Windows = $windows }
}

function Close-OwnedRoots([int[]]$Roots) {
    $inventory = Get-ProcessInventory
    $ownedTree = @(Get-Tree $Roots $inventory)
    $ownedIds = @($ownedTree | ForEach-Object { [int]$_.ProcessId })
    foreach ($id in $Roots) {
        $process = Get-Process -Id $id -ErrorAction SilentlyContinue
        if ($process -and $process.MainWindowHandle -ne 0) { [void]$process.CloseMainWindow() }
    }
    $deadline = (Get-Date).AddSeconds(12)
    do {
        $alive = @($ownedIds | Where-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue })
        if ($alive.Count -eq 0) { return }
        Start-Sleep -Milliseconds 250
    } while ((Get-Date) -lt $deadline)
    throw "Graceful benchmark cleanup failed for owned process-family PID(s): $($alive -join ', '). No forced termination was attempted."
}

function Measure-Run([string]$Scenario, [int]$Views, [int]$Trial, $Started, [string]$AppKind) {
    Start-Sleep -Seconds $SettledSeconds
    $inventory = Get-ProcessInventory
    foreach ($id in $Started.Roots) { Assert-Root $id ($(if ($AppKind -eq 'Polydeck') { $app } else { $edge })) $inventory }
    $allSamples = [System.Collections.Generic.List[object]]::new()
    $processSeen = [System.Collections.Generic.HashSet[int]]::new()
    $cpuPrevious = @{}
    $windowConfigured = $Started.Title
    for ($second = 0; $second -lt $SampleSeconds; $second++) {
        $inventory = Get-ProcessInventory
        foreach ($id in $Started.Roots) { Assert-Root $id ($(if ($AppKind -eq 'Polydeck') { $app } else { $edge })) $inventory }
        $tree = @(Get-Tree $Started.Roots $inventory)
        if ($tree.Count -eq 0 -or @($tree | Where-Object { [int]$_.ProcessId -in $Started.Roots }).Count -ne $Started.Roots.Count) {
            throw "Invalid benchmark: zero/missing verified process family during '$Scenario'."
        }
        $timestamp = Get-Date
        $cpuTotal = 0.0; $memory = 0L; $workingSet = 0L
        foreach ($row in $tree) {
            $pid = [int]$row.ProcessId
            [void]$processSeen.Add($pid)
            $proc = Get-Process -Id $pid -ErrorAction SilentlyContinue
            if (!$proc) { continue }
            $cpuNow = [double]$proc.CPU
            if ($cpuPrevious.ContainsKey($pid)) { $cpuTotal += [Math]::Max(0, $cpuNow - $cpuPrevious[$pid]) }
            $cpuPrevious[$pid] = $cpuNow
            $private = [long]$proc.PrivateMemorySize64
            $ws = [long]$proc.WorkingSet64
            $memory += $private; $workingSet += $ws
            $sampleRows.Add([pscustomobject]@{
                scenario=$Scenario; views=$Views; trial=$Trial; sample_index=$second; sampled_at=$timestamp.ToString('o')
                pid=$pid; parent_pid=[int]$row.ParentProcessId; process_name=$row.Name; executable_path=$row.ExecutablePath
                command_line=$row.CommandLine; private_bytes=$private; working_set_bytes=$ws; cumulative_cpu_seconds=$cpuNow
                root_pids=($Started.Roots -join ';'); attribution='Verified recursive Win32_Process ParentProcessId tree rooted at Start-Process PID; executable path matched.'
            })
        }
        $allSamples.Add([pscustomobject]@{ time=$timestamp; private=$memory; working=$workingSet; cpu=$cpuTotal; count=$tree.Count })
        if ($second + 1 -lt $SampleSeconds) { Start-Sleep -Seconds 1 }
    }
    $privateValues = @($allSamples | ForEach-Object { $_.private })
    $cpuValues = @($allSamples | ForEach-Object { $_.cpu })
    if ($privateValues.Count -ne $SampleSeconds -or ($privateValues | Where-Object { $_ -le 0 }).Count -gt 0) {
        throw "Invalid benchmark: incomplete or zero memory samples for '$Scenario'."
    }
    $startMemory = [double]$privateValues[0]; $endMemory = [double]$privateValues[-1]
    $avgCpu = ($cpuValues | Measure-Object -Average).Average
    $cpuPercent = 100.0 * [double]$avgCpu / [Environment]::ProcessorCount
    $runRows.Add([pscustomobject]@{
        scenario=$Scenario; app=$AppKind; views=$Views; trial=$Trial; settled_seconds=$SettledSeconds; sample_seconds=$SampleSeconds
        verified_root_pids=($Started.Roots -join ';'); unique_process_count=$processSeen.Count; process_ids=(($processSeen | Sort-Object) -join ';')
        launch_to_verified_window_ms=$Started.LaunchMs; verified_ui_state=$windowConfigured
        avg_private_bytes=[long](($privateValues | Measure-Object -Average).Average); peak_private_bytes=[long](($privateValues | Measure-Object -Maximum).Maximum)
        start_private_bytes=[long]$startMemory; end_private_bytes=[long]$endMemory; memory_growth_bytes=[long]($endMemory-$startMemory)
        avg_working_set_bytes=[long](($allSamples | ForEach-Object working | Measure-Object -Average).Average)
        avg_cpu_percent_all_cores=[Math]::Round($cpuPercent,3); avg_tree_process_count=[Math]::Round((($allSamples | ForEach-Object count | Measure-Object -Average).Average),2)
        attribution='Root PID path verified; recursive parent-child process tree; raw PID/path/command line and per-second counters in companion CSV.'
    })
}

if (!(Test-Path $app)) { throw 'Build the app first.' }
if (!$SkipEdge -and !$edge) { throw 'Microsoft Edge executable was not found in either standard Program Files location.' }
if ($SettledSeconds -lt 1 -or $SampleSeconds -lt 3 -or $Trials -lt 1) { throw 'Use at least 1 settled second, 3 sampled seconds, and 1 trial.' }
$existingApp = @(Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -and [IO.Path]::GetFullPath($_.ExecutablePath) -ieq $app })
if ($existingApp.Count -gt 0) { throw "Close the existing Polydeck+ window before benchmarking; found verified PID(s): $(($existingApp.ProcessId) -join ', ')." }
New-Item -ItemType Directory -Force -Path $evidence, $testRoot | Out-Null
$runtime = Get-Item $app
$runtimeVersion = (Get-Item (Join-Path ${env:ProgramFiles(x86)} 'Microsoft\EdgeWebView\Application\msedgewebview2.exe') -ErrorAction SilentlyContinue).VersionInfo.FileVersion
try {
foreach ($views in @(1,2,4)) {
    foreach ($trial in 1..$Trials) {
        $tag = "v$views-t$trial"
        $poly = Start-Polydeck $views
        try { Measure-Run "Polydeck-$views-views" $views $trial $poly 'Polydeck' }
        finally { Close-OwnedRoots $poly.Roots }
        if (!$SkipEdge) {
            $edgeTabs = Start-EdgeTabs $views $tag
            try { Measure-Run "Edge-$views-ordinary-tabs" $views $trial $edgeTabs 'Edge' }
            finally { Close-OwnedRoots $edgeTabs.Roots }
            $edgeWindows = Start-EdgeWindows $views $tag
            try { Measure-Run "Edge-$views-visible-windows" $views $trial $edgeWindows 'Edge' }
            finally { Close-OwnedRoots $edgeWindows.Roots }
        }
    }
}
}
finally {
    $runRows | ForEach-Object { $_ | Add-Member -NotePropertyName app_file_version -NotePropertyValue $runtime.VersionInfo.FileVersion -Force; $_ | Add-Member -NotePropertyName webview2_runtime_version -NotePropertyValue $runtimeVersion -Force }
    $runRows | Export-Csv -NoTypeInformation -Encoding utf8 -Path $summaryPath
    $sampleRows | Export-Csv -NoTypeInformation -Encoding utf8 -Path $rawPath
}
$runRows | Format-Table scenario,trial,verified_root_pids,unique_process_count,avg_private_bytes,avg_cpu_percent_all_cores -AutoSize
Write-Host "Summary: $summaryPath"
Write-Host "Raw attribution evidence: $rawPath"
