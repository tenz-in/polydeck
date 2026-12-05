param(
    [Parameter(Mandatory=$true)][int]$RootPid,
    [int]$SampleSeconds = 60
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$app = (Resolve-Path (Join-Path $root 'target\debug\polydeck-plus.exe')).Path
$output = Join-Path $root 'docs\evidence\phase-c-lifecycle-processes.csv'

function Get-Inventory {
    @(Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name, ExecutablePath, CommandLine)
}

function Get-Family([int]$Id, $Inventory) {
    $ids = [System.Collections.Generic.HashSet[int]]::new()
    [void]$ids.Add($Id)
    do {
        $changed = $false
        foreach ($item in $Inventory) {
            if ($ids.Contains([int]$item.ParentProcessId) -and $ids.Add([int]$item.ProcessId)) { $changed = $true }
        }
    } while ($changed)
    @($Inventory | Where-Object { $ids.Contains([int]$_.ProcessId) })
}

$rows = [System.Collections.Generic.List[object]]::new()
$memoryTotals = [System.Collections.Generic.List[long]]::new()
$cpuPrevious = @{}
$inventory = Get-Inventory
$rootProcess = $inventory | Where-Object { [int]$_.ProcessId -eq $RootPid } | Select-Object -First 1
if (!$rootProcess -or !$rootProcess.ExecutablePath -or [IO.Path]::GetFullPath($rootProcess.ExecutablePath) -ine $app) {
    throw "Refusing lifecycle monitor: PID $RootPid is absent or its executable path does not match '$app'."
}
if ($SampleSeconds -lt 10) { throw 'Use at least 10 seconds to capture a baseline, soak, and recovery period.' }

for ($sample = 0; $sample -lt $SampleSeconds; $sample++) {
    $inventory = Get-Inventory
    $rootProcess = $inventory | Where-Object { [int]$_.ProcessId -eq $RootPid } | Select-Object -First 1
    if (!$rootProcess -or [IO.Path]::GetFullPath($rootProcess.ExecutablePath) -ine $app) {
        throw "Lifecycle monitor stopped: verified Polydeck root PID $RootPid exited or changed identity."
    }
    $family = @(Get-Family $RootPid $inventory)
    if ($family.Count -eq 0) { throw 'Lifecycle monitor rejected a zero-process sample.' }
    $time = Get-Date
    $privateTotal = 0L; $workingTotal = 0L; $cpuDelta = 0.0
    foreach ($item in $family) {
        $pid = [int]$item.ProcessId
        $process = Get-Process -Id $pid -ErrorAction SilentlyContinue
        if (!$process) { continue }
        $cpu = [double]$process.CPU
        $processCpuDelta = 0.0
        if ($cpuPrevious.ContainsKey($pid)) { $processCpuDelta = [Math]::Max(0, $cpu - $cpuPrevious[$pid]) }
        $cpuDelta += $processCpuDelta
        $cpuPrevious[$pid] = $cpu
        $private = [long]$process.PrivateMemorySize64
        $working = [long]$process.WorkingSet64
        $privateTotal += $private; $workingTotal += $working
        $rows.Add([pscustomobject]@{
            sample_index=$sample; sampled_at=$time.ToString('o'); root_pid=$RootPid; pid=$pid; parent_pid=[int]$item.ParentProcessId
            process_name=$item.Name; executable_path=$item.ExecutablePath; command_line=$item.CommandLine
            private_bytes=$private; working_set_bytes=$working; cumulative_cpu_seconds=$cpu; cpu_delta_since_previous_seconds=$processCpuDelta
            attribution='Verified recursive Win32_Process parent-child tree rooted at the exact Polydeck executable PID.'
        })
    }
    if ($privateTotal -le 0 -or $workingTotal -le 0) { throw "Lifecycle monitor rejected zero-memory sample $sample." }
    $memoryTotals.Add($privateTotal)
    Write-Progress -Activity 'Polydeck lifecycle process monitor' -Status "Sample $($sample + 1) of $SampleSeconds; $($family.Count) attributed processes" -PercentComplete (($sample + 1) * 100 / $SampleSeconds)
    if ($sample + 1 -lt $SampleSeconds) { Start-Sleep -Seconds 1 }
}

New-Item -ItemType Directory -Force -Path (Split-Path $output) | Out-Null
$rows | Export-Csv -NoTypeInformation -Encoding utf8 -Path $output
$half = [Math]::Max(1, [int][Math]::Floor($memoryTotals.Count / 2))
$firstMean = ($memoryTotals | Select-Object -First $half | Measure-Object -Average).Average
$lastMean = ($memoryTotals | Select-Object -Last $half | Measure-Object -Average).Average
[pscustomobject]@{
    root_pid=$RootPid; sample_seconds=$SampleSeconds; valid_samples=$memoryTotals.Count
    baseline_private_bytes=[long]$firstMean; final_private_bytes=[long]$lastMean; growth_bytes=[long]($lastMean - $firstMean)
    unique_process_count=@($rows.pid | Sort-Object -Unique).Count; raw_evidence=$output
} | Format-List
