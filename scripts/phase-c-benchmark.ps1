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
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc callback, IntPtr lParam);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);
    [DllImport("user32.dll", SetLastError=true)] public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam, uint flags, uint timeout, out IntPtr result);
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

function Get-EdgeBrowserRoot([int]$Port, $Inventory) {
    $pattern = "--remote-debugging-port=$Port(?:\s|$)"
    $roots = @($Inventory | Where-Object {
        $_.Name -eq 'msedge.exe' -and $_.ExecutablePath -and
        [IO.Path]::GetFullPath($_.ExecutablePath) -ieq [IO.Path]::GetFullPath($edge) -and
        $_.CommandLine -match $pattern -and $_.CommandLine -notmatch '--type='
    })
    if ($roots.Count -ne 1) { throw "Invalid Edge benchmark: expected one verified browser process for unique debugging port $Port; found $($roots.Count)." }
    $roots[0]
}

function Get-VisibleFamilyWindows([int[]]$ProcessIds) {
    $ids = [System.Collections.Generic.HashSet[int]]::new()
    foreach ($id in $ProcessIds) { [void]$ids.Add([int]$id) }
    $found = [System.Collections.Generic.List[object]]::new()
    $callback = [PhaseCWindowCheck+EnumWindowsProc]{
        param([IntPtr]$handle, [IntPtr]$unused)
        $owner = [uint32]0
        [void][PhaseCWindowCheck]::GetWindowThreadProcessId($handle, [ref]$owner)
        if ($ids.Contains([int]$owner) -and [PhaseCWindowCheck]::IsWindowVisible($handle) -and -not [PhaseCWindowCheck]::IsIconic($handle)) {
            $rect = New-Object PhaseCWindowCheck+RECT
            if ([PhaseCWindowCheck]::GetWindowRect($handle, [ref]$rect) -and ($rect.Right-$rect.Left) -ge 500 -and ($rect.Bottom-$rect.Top) -ge 400) {
                $found.Add([pscustomobject]@{ pid=[int]$owner; handle=$handle.ToInt64(); left=$rect.Left; top=$rect.Top; right=$rect.Right; bottom=$rect.Bottom })
            }
        }
        return $true
    }
    [void][PhaseCWindowCheck]::EnumWindows($callback, [IntPtr]::Zero)
    @($found)
}

function Close-FamilyWindowsGracefully([int[]]$ProcessIds) {
    $ids = [System.Collections.Generic.HashSet[int]]::new()
    foreach ($id in $ProcessIds) { [void]$ids.Add([int]$id) }
    $handles = [System.Collections.Generic.List[IntPtr]]::new()
    $callback = [PhaseCWindowCheck+EnumWindowsProc]{
        param([IntPtr]$handle, [IntPtr]$unused)
        $owner = [uint32]0
        [void][PhaseCWindowCheck]::GetWindowThreadProcessId($handle, [ref]$owner)
        if ($ids.Contains([int]$owner)) { $handles.Add($handle) }
        return $true
    }
    [void][PhaseCWindowCheck]::EnumWindows($callback, [IntPtr]::Zero)
    foreach ($handle in $handles) {
        $result = [IntPtr]::Zero
        [void][PhaseCWindowCheck]::SendMessageTimeout($handle, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero, 0x0002, 5000, [ref]$result)
    }
}

function Close-EdgeRootGracefully([int]$RootPid, $Inventory) {
    $rootProcess = $Inventory | Where-Object { [int]$_.ProcessId -eq $RootPid } | Select-Object -First 1
    if (!$rootProcess -or $rootProcess.Name -ne 'msedge.exe') { return }
    $match = [regex]::Match([string]$rootProcess.CommandLine, '--remote-debugging-port=(\d+)')
    if (!$match.Success) { return }
    $socket = $null
    try {
        $port = [int]$match.Groups[1].Value
        $version = Invoke-RestMethod -Uri "http://127.0.0.1:$port/json/version" -TimeoutSec 2
        $socket = [System.Net.WebSockets.ClientWebSocket]::new()
        [void]$socket.ConnectAsync([uri]$version.webSocketDebuggerUrl, [Threading.CancellationToken]::None).GetAwaiter().GetResult()
        $message = [Text.Encoding]::UTF8.GetBytes('{"id":1,"method":"Browser.close"}')
        [void]$socket.SendAsync([ArraySegment[byte]]::new($message), [System.Net.WebSockets.WebSocketMessageType]::Text, $true, [Threading.CancellationToken]::None).GetAwaiter().GetResult()
    } catch { }
    finally { if ($socket) { $socket.Dispose() } }
}

function Start-Polydeck([int]$Views) {
    $owned = Start-Process -FilePath $app -ArgumentList @('--phase-c-visible-views', "$Views") -WorkingDirectory $root -PassThru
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
            return [pscustomobject]@{ Roots = @($owned.Id); LauncherPid = $owned.Id; LaunchMs = $timer.Elapsed.TotalMilliseconds; Title = $title }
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
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $launcher = Start-Process -FilePath $edge -ArgumentList $arguments -WorkingDirectory $root -PassThru
    try {
        $pages = Wait-ForEdgeTargets $port $Views
        $inventory = Get-ProcessInventory
        $browser = Get-EdgeBrowserRoot $port $inventory
        Assert-Root ([int]$browser.ProcessId) $edge $inventory
        $tree = @(Get-Tree @([int]$browser.ProcessId) $inventory)
        $timer.Stop()
        [pscustomobject]@{ Roots = @([int]$browser.ProcessId); LauncherPid = $launcher.Id; LaunchMs = $timer.Elapsed.TotalMilliseconds; Title = "verified Edge browser process=$($browser.ProcessId); CDP page targets=$($pages.Count); one browser window; port=$port"; Port = $port; TargetCount = $pages.Count }
    } catch {
        $inventory = Get-ProcessInventory
        $browser = @($inventory | Where-Object { $_.Name -eq 'msedge.exe' -and $_.CommandLine -match "--remote-debugging-port=$Port(?:\s|$)" -and $_.CommandLine -notmatch '--type=' }) | Select-Object -First 1
        if ($browser) { Close-OwnedRoots @([int]$browser.ProcessId) }
        throw
    }
}

function Start-EdgeWindows([int]$Views, [string]$Tag) {
    $roots = [System.Collections.Generic.List[int]]::new()
    $launchers = [System.Collections.Generic.List[int]]::new()
    $ports = [System.Collections.Generic.List[int]]::new()
    $positions = @('0,0','960,0','0,600','960,600')
    $total = [Diagnostics.Stopwatch]::StartNew()
    for ($i = 0; $i -lt $Views; $i++) {
        $profile = Join-Path $testRoot "edge-window-$Tag-$i"
        $port = 25000 + $i + (Get-Random -Minimum 1 -Maximum 1000)
        $proc = Start-Process -FilePath $edge -ArgumentList @(
            "--user-data-dir=$profile", "--remote-debugging-port=$port", '--no-first-run', '--no-default-browser-check', '--new-window',
            "--window-position=$($positions[$i])", '--window-size=960,600', $fixture
        ) -WorkingDirectory $root -PassThru
        $launchers.Add($proc.Id); $ports.Add($port)
        [void](Wait-ForEdgeTargets $port 1)
        $inventory = Get-ProcessInventory
        $browser = Get-EdgeBrowserRoot $port $inventory
        $roots.Add([int]$browser.ProcessId)
    }
    $inventory = Get-ProcessInventory
    foreach ($id in $roots) { Assert-Root $id $edge $inventory }
    $windows = @()
    foreach ($id in $roots) {
        $family = @(Get-Tree @($id) $inventory | ForEach-Object { [int]$_.ProcessId })
        $familyWindows = @(Get-VisibleFamilyWindows $family)
        if ($familyWindows.Count -ne 1) { throw "Invalid Edge window benchmark: browser family $id has $($familyWindows.Count) visible top-level windows; expected one." }
        $windows += $familyWindows
    }
    if ($windows.Count -ne $Views) { throw "Invalid Edge window benchmark: expected $Views visible windows; found $($windows.Count)." }
    $total.Stop()
    $geometry = ($windows | ForEach-Object { "PID $($_.pid):$($_.left),$($_.top)-$($_.right),$($_.bottom)" }) -join '; '
    [pscustomobject]@{ Roots = @($roots); LauncherPids = @($launchers); LaunchMs = $total.Elapsed.TotalMilliseconds; Title = "verified visible, unminimized Edge windows=$($windows.Count); CDP pages=1 per window; $geometry"; Ports = @($ports); TargetCount = $Views; Windows = $windows }
}

function Close-OwnedRoots([int[]]$Roots) {
    $inventory = Get-ProcessInventory
    $ownedTree = @(Get-Tree $Roots $inventory)
    $ownedIds = @($ownedTree | ForEach-Object { [int]$_.ProcessId })
    foreach ($id in $Roots) { Close-EdgeRootGracefully $id $inventory }
    Close-FamilyWindowsGracefully $ownedIds
    $windows = @(Get-VisibleFamilyWindows $ownedIds)
    $windowOwners = @($windows | Select-Object -ExpandProperty pid -Unique)
    foreach ($id in $windowOwners) {
        $process = Get-Process -Id $id -ErrorAction SilentlyContinue
        if ($process) { [void]$process.CloseMainWindow() }
    }
    foreach ($id in $Roots) {
        $process = Get-Process -Id $id -ErrorAction SilentlyContinue
        if ($process -and $process.MainWindowHandle -ne 0) { [void]$process.CloseMainWindow() }
    }
    # WebView2 descendants can take longer than the app window to shut down.
    $deadline = (Get-Date).AddSeconds(30)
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
            $processId = [int]$row.ProcessId
            [void]$processSeen.Add($processId)
            $proc = Get-Process -Id $processId -ErrorAction SilentlyContinue
            if (!$proc) { continue }
            $cpuNow = [double]$proc.CPU
            if ($cpuPrevious.ContainsKey($processId)) { $cpuTotal += [Math]::Max(0, $cpuNow - $cpuPrevious[$processId]) }
            $cpuPrevious[$processId] = $cpuNow
            $private = [long]$proc.PrivateMemorySize64
            $ws = [long]$proc.WorkingSet64
            $memory += $private; $workingSet += $ws
            $sampleRows.Add([pscustomobject]@{
                scenario=$Scenario; views=$Views; trial=$Trial; sample_index=$second; sampled_at=$timestamp.ToString('o')
                pid=$processId; parent_pid=[int]$row.ParentProcessId; process_name=$row.Name
                executable_kind=$(if ($row.ExecutablePath -and [IO.Path]::GetFullPath($row.ExecutablePath) -ieq [IO.Path]::GetFullPath($app)) { 'Polydeck executable' } elseif ($edge -and $row.ExecutablePath -and [IO.Path]::GetFullPath($row.ExecutablePath) -ieq [IO.Path]::GetFullPath($edge)) { 'Edge executable' } elseif ($row.Name -eq 'msedgewebview2.exe') { 'WebView2 runtime' } else { 'Attributed child process' })
                executable_path_available=[bool]$row.ExecutablePath; command_line='REDACTED; test profile, browser port and launch switches verified locally'
                private_bytes=$private; working_set_bytes=$ws; cumulative_cpu_seconds=$cpuNow
                root_pids=($Started.Roots -join ';'); launcher_pids=(@($Started.LauncherPid) + @($Started.LauncherPids) | Where-Object { $_ } | Sort-Object -Unique) -join ';'
                attribution='Verified root executable and recursive Win32_Process ParentProcessId tree; Edge browser root additionally matched a unique localhost DevTools port.'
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
        verified_root_pids=($Started.Roots -join ';'); launcher_pids=(@($Started.LauncherPid) + @($Started.LauncherPids) | Where-Object { $_ } | Sort-Object -Unique) -join ';'
        unique_process_count=$processSeen.Count; process_ids=(($processSeen | Sort-Object) -join ';')
        launch_to_verified_window_ms=$Started.LaunchMs; verified_ui_state=$windowConfigured
        avg_private_bytes=[long](($privateValues | Measure-Object -Average).Average); peak_private_bytes=[long](($privateValues | Measure-Object -Maximum).Maximum)
        start_private_bytes=[long]$startMemory; end_private_bytes=[long]$endMemory; memory_growth_bytes=[long]($endMemory-$startMemory)
        avg_working_set_bytes=[long](($allSamples | ForEach-Object working | Measure-Object -Average).Average)
        avg_cpu_percent_all_cores=[Math]::Round($cpuPercent,3); avg_tree_process_count=[Math]::Round((($allSamples | ForEach-Object count | Measure-Object -Average).Average),2)
        process_cleanup_verified=$false
        attribution='Root PID executable path verified; recursive parent-child process tree; local DevTools port identifies Edge browser roots; command lines and machine paths are redacted from repository evidence.'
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
        finally { Close-OwnedRoots $poly.Roots; if ($runRows.Count -gt 0 -and $runRows[-1].scenario -eq "Polydeck-$views-views") { $runRows[-1].process_cleanup_verified = $true } }
        if (!$SkipEdge) {
            $edgeTabs = Start-EdgeTabs $views $tag
            try { Measure-Run "Edge-$views-ordinary-tabs" $views $trial $edgeTabs 'Edge' }
            finally { Close-OwnedRoots $edgeTabs.Roots; if ($runRows.Count -gt 0 -and $runRows[-1].scenario -eq "Edge-$views-ordinary-tabs") { $runRows[-1].process_cleanup_verified = $true } }
            $edgeWindows = Start-EdgeWindows $views $tag
            try { Measure-Run "Edge-$views-visible-windows" $views $trial $edgeWindows 'Edge' }
            finally { Close-OwnedRoots $edgeWindows.Roots; if ($runRows.Count -gt 0 -and $runRows[-1].scenario -eq "Edge-$views-visible-windows") { $runRows[-1].process_cleanup_verified = $true } }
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
