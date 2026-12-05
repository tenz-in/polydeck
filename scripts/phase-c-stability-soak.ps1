param(
    [Parameter(Mandatory=$true)][string]$AppPath,
    [int]$DurationMinutes = 120,
    [int]$SampleIntervalSeconds = 60
)

$ErrorActionPreference = 'Stop'
if ($DurationMinutes -lt 1 -or $SampleIntervalSeconds -lt 5) { throw 'Use at least a 1-minute duration and a 5-second sample interval.' }
$app = (Resolve-Path $AppPath).Path
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$output = Join-Path $root 'docs\evidence\phase-c-stability-soak.csv'
$summaryOutput = Join-Path $root 'docs\evidence\phase-c-stability-soak-summary.json'
$rows = [System.Collections.Generic.List[object]]::new()
$aliases = [System.Collections.Generic.Dictionary[int,string]]::new()
$nextAlias = 1

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class PhaseCStabilityWindow {
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll", SetLastError=true)] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);
    [DllImport("user32.dll")] public static extern void keybd_event(byte virtualKey, byte scanCode, uint flags, UIntPtr extraInfo);
}
'@

function Get-Alias([int]$Id) {
    if (-not $script:aliases.ContainsKey($Id)) {
        $aliasText = 'P{0:D3}' -f $script:nextAlias
        $script:aliases.Add($Id,$aliasText)
        [void]($script:nextAlias++)
    }
    return $script:aliases[$Id]
}
function Get-Inventory { @(Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,Name,ExecutablePath,CreationDate) }
function Get-Family([int]$RootPid,$Inventory) {
    $rootRow = $Inventory | Where-Object { [int]$_.ProcessId -eq $RootPid } | Select-Object -First 1
    if (!$rootRow) { throw 'The verified app root is missing from process inventory.' }
    $rootCreated = [datetime]$rootRow.CreationDate
    $ids = [System.Collections.Generic.HashSet[int]]::new(); [void]$ids.Add($RootPid)
    do {
        $changed = $false
        foreach ($item in $Inventory) {
            if ([datetime]$item.CreationDate -lt $rootCreated) { continue }
            if ($ids.Contains([int]$item.ParentProcessId) -and $ids.Add([int]$item.ProcessId)) { $changed = $true }
        }
    } while ($changed)
    @($Inventory | Where-Object { $ids.Contains([int]$_.ProcessId) })
}

$existing = @(Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -and [IO.Path]::GetFullPath($_.ExecutablePath) -ieq $app })
if ($existing.Count -gt 0) { throw 'A process using the selected Polydeck test executable is already running.' }
$tracePath = Join-Path $env:LOCALAPPDATA 'PolydeckPlus\phase-c\diagnostics\shutdown-lifecycle.log'
$started = Start-Process -FilePath $app -ArgumentList @('--phase-c-native-views','4','--phase-c-visible-views','4') -WorkingDirectory $root -PassThru
$rootPid = [int]$started.Id
$startedAt = Get-Date
$deadline = $startedAt.AddSeconds(60)
do {
    Start-Sleep -Milliseconds 300
    $inventory = Get-Inventory
    $row = $inventory | Where-Object { [int]$_.ProcessId -eq $rootPid } | Select-Object -First 1
    if (!$row -or [IO.Path]::GetFullPath($row.ExecutablePath) -ine $app) { throw 'Polydeck root failed executable-path verification during startup.' }
    $title = (Get-Process -Id $rootPid -ErrorAction Stop).MainWindowTitle
    if ($title -match '\[native=4; visible=4; configured=4\]') { break }
} while ((Get-Date) -lt $deadline)
if ($title -notmatch '\[native=4; visible=4; configured=4\]') { throw 'Polydeck did not expose the verified four-view title within 60 seconds.' }

$sampleCount = [int][Math]::Ceiling(($DurationMinutes * 60) / $SampleIntervalSeconds) + 1
$cpuPrevious = @{}
$privateTotals = [System.Collections.Generic.List[long]]::new()
$cpuPercents = [System.Collections.Generic.List[double]]::new()
$previousSampleAt = $null
$firstSampleAt = $null
for ($sample = 0; $sample -lt $sampleCount; $sample++) {
    $sampleTime = Get-Date
    if ($null -eq $firstSampleAt) { $firstSampleAt = $sampleTime }
    $inventory = Get-Inventory
    $rootRow = $inventory | Where-Object { [int]$_.ProcessId -eq $rootPid } | Select-Object -First 1
    if (!$rootRow -or [IO.Path]::GetFullPath($rootRow.ExecutablePath) -ine $app) { throw "Stability soak failed: verified app root exited or changed identity at sample $sample." }
    $family = @(Get-Family $rootPid $inventory)
    if ($family.Count -lt 2) { throw "Stability soak rejected incomplete process family at sample $sample." }
    $privateTotal = 0L; $workingTotal = 0L; $cpuDelta = 0.0
    foreach ($item in $family) {
        $procId = [int]$item.ProcessId
        $proc = Get-Process -Id $procId -ErrorAction SilentlyContinue
        if (!$proc) { continue }
        $cpuNow = [double]$proc.CPU
        $delta = if ($cpuPrevious.ContainsKey($procId)) { [Math]::Max(0, $cpuNow - $cpuPrevious[$procId]) } else { 0.0 }
        $cpuPrevious[$procId] = $cpuNow; $cpuDelta += $delta
        $private = [long]$proc.PrivateMemorySize64; $working = [long]$proc.WorkingSet64
        $privateTotal += $private; $workingTotal += $working
        $rows.Add([pscustomobject]@{
            sample_index=$sample; sampled_at=$sampleTime.ToString('o'); pid=(Get-Alias $procId)
            parent_pid=(Get-Alias ([int]$item.ParentProcessId)); process_name=$item.Name
            private_bytes=$private; working_set_bytes=$working; cumulative_cpu_seconds=$cpuNow; cpu_delta_seconds=$delta
            process_family_count=$family.Count; attribution='Verified root executable path; recursive parent PID tree; descendants created after root startup.'
        })
    }
    if ($privateTotal -le 0 -or $workingTotal -le 0) { throw "Stability soak rejected zero memory at sample $sample." }
    $privateTotals.Add($privateTotal)
    if ($null -ne $previousSampleAt) {
        $elapsedSeconds = ($sampleTime - $previousSampleAt).TotalSeconds
        if ($elapsedSeconds -le 0) { throw "Stability soak rejected non-positive sample interval at sample $sample." }
        $cpuPercent = 100.0 * $cpuDelta / $elapsedSeconds / [Environment]::ProcessorCount
        $cpuPercents.Add($cpuPercent)
    }
    $previousSampleAt = $sampleTime
    Write-Progress -Activity 'Polydeck Phase C stability soak' -Status "Sample $($sample + 1) of $sampleCount; attributed processes $($family.Count)" -PercentComplete (($sample + 1) * 100 / $sampleCount)
    if ($sample + 1 -lt $sampleCount) { Start-Sleep -Seconds $SampleIntervalSeconds }
}

$firstCount = [Math]::Max(1,[int][Math]::Floor($privateTotals.Count * 0.1))
$baseline = ($privateTotals | Select-Object -First $firstCount | Measure-Object -Average).Average
$final = ($privateTotals | Select-Object -Last $firstCount | Measure-Object -Average).Average
$rows | Export-Csv -NoTypeInformation -Encoding utf8 -Path $output
$summary = [pscustomobject]@{
    duration_minutes=$DurationMinutes; sample_interval_seconds=$SampleIntervalSeconds; valid_samples=$privateTotals.Count
    view_count=4; mean_private_bytes=[long](($privateTotals | Measure-Object -Average).Average)
    baseline_private_bytes=[long]$baseline; final_private_bytes=[long]$final; edge_growth_bytes=[long]($final-$baseline)
    mean_working_set_bytes=[long](($rows | Group-Object sample_index | ForEach-Object { ($_.Group | Measure-Object working_set_bytes -Sum).Sum } | Measure-Object -Average).Average)
    mean_idle_cpu_percent_all_cores=[Math]::Round((($cpuPercents | Measure-Object -Average).Average),3)
    cpu_intervals=$cpuPercents.Count; elapsed_seconds=[Math]::Round(($sampleTime-$firstSampleAt).TotalSeconds,1)
    process_cleanup_verified=$false; run_exit_event_verified=$false
    raw_evidence='phase-c-stability-soak.csv'
}

$foregroundReady = $false
$window = (Get-Process -Id $rootPid -ErrorAction Stop).MainWindowHandle
if ($window -ne [IntPtr]::Zero -and [PhaseCStabilityWindow]::SetForegroundWindow($window)) {
    Start-Sleep -Milliseconds 300
    $foreground = [PhaseCStabilityWindow]::GetForegroundWindow(); $foregroundPid = [uint32]0
    if ($foreground -ne [IntPtr]::Zero) { [void][PhaseCStabilityWindow]::GetWindowThreadProcessId($foreground,[ref]$foregroundPid) }
    if ($foregroundPid -eq $rootPid) { $foregroundReady = $true }
}
if ($foregroundReady) {
    [PhaseCStabilityWindow]::keybd_event(0x12,0,0,[UIntPtr]::Zero)
    [PhaseCStabilityWindow]::keybd_event(0x73,0,0,[UIntPtr]::Zero)
    [PhaseCStabilityWindow]::keybd_event(0x73,0,2,[UIntPtr]::Zero)
    [PhaseCStabilityWindow]::keybd_event(0x12,0,2,[UIntPtr]::Zero)
    $closeDeadline = (Get-Date).AddSeconds(30)
    do {
        Start-Sleep -Milliseconds 250
        $inventory = Get-Inventory
        if (@($inventory | Where-Object { [int]$_.ProcessId -eq $rootPid }).Count -eq 0) { $family = @(); break }
        $family = @(Get-Family $rootPid $inventory)
    } while ($family.Count -gt 0 -and (Get-Date) -lt $closeDeadline)
    $summary.process_cleanup_verified = ($family.Count -eq 0)
    if (Test-Path $tracePath) { $summary.run_exit_event_verified = [bool](Select-String -Path $tracePath -Pattern "pid=$rootPid run-exit(?:\s|$)" -Quiet) }
}
$summary | ConvertTo-Json | Set-Content -Encoding utf8 -Path $summaryOutput
$summary | Format-List
if (!$foregroundReady) { throw 'Stability soak completed, but the benchmark window could not be safely foregrounded for Alt+F4; no keystrokes were sent.' }
if (!$summary.process_cleanup_verified -or !$summary.run_exit_event_verified) { throw 'Stability soak completed, but graceful process cleanup or the matching RunEvent::Exit was not verified. No forced termination was attempted.' }
