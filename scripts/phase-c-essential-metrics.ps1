param(
    [ValidateSet('ColdStart','Idle4')][string]$Mode = 'ColdStart',
    [string]$AppPath = '',
    [int]$Launches = 10,
    [int]$DurationSeconds = 300,
    [int]$SampleIntervalSeconds = 5
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$candidate = if ($AppPath) { $AppPath } else { Join-Path $root 'target\phase-c-closure-profile-probe\release\polydeck-plus.exe' }
$app = (Resolve-Path $candidate).Path
$evidence = Join-Path $root 'docs\evidence'
$testLocal = Join-Path $env:TEMP 'PolydeckPlus-PhaseC-Essential-Test'
$originalLocal = $env:LOCALAPPDATA
$env:LOCALAPPDATA = $testLocal
New-Item -ItemType Directory -Force -Path $testLocal,$evidence | Out-Null

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
public static class PhaseCMemory {
    [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)]
    public struct ProcessEntry32 {
        public uint dwSize; public uint cntUsage; public uint th32ProcessID; public UIntPtr th32DefaultHeapID;
        public uint th32ModuleID; public uint cntThreads; public uint th32ParentProcessID; public int pcPriClassBase; public uint dwFlags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst=260)] public string szExeFile;
    }
    [StructLayout(LayoutKind.Sequential)] public struct Counters {
        public uint cb; public uint PageFaultCount; public UIntPtr PeakWorkingSetSize; public UIntPtr WorkingSetSize;
        public UIntPtr QuotaPeakPagedPoolUsage; public UIntPtr QuotaPagedPoolUsage; public UIntPtr QuotaPeakNonPagedPoolUsage; public UIntPtr QuotaNonPagedPoolUsage;
        public UIntPtr PagefileUsage; public UIntPtr PeakPagefileUsage; public UIntPtr PrivateUsage; public UIntPtr PrivateWorkingSetSize; public ulong SharedCommitUsage;
    }
    [DllImport("kernel32.dll", SetLastError=true)] static extern IntPtr CreateToolhelp32Snapshot(uint flags, uint processId);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool Process32FirstW(IntPtr snapshot, ref ProcessEntry32 entry);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool Process32NextW(IntPtr snapshot, ref ProcessEntry32 entry);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("psapi.dll", SetLastError=true)] public static extern bool GetProcessMemoryInfo(IntPtr process, ref Counters counters, uint size);
    public static List<ProcessEntry32> Snapshot() {
        var result = new List<ProcessEntry32>(); var h=CreateToolhelp32Snapshot(2,0); if (h==IntPtr.Zero || h==new IntPtr(-1)) throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
        try { var e=new ProcessEntry32(); e.dwSize=(uint)Marshal.SizeOf(typeof(ProcessEntry32)); if(Process32FirstW(h,ref e)){ do { result.Add(e); e.dwSize=(uint)Marshal.SizeOf(typeof(ProcessEntry32)); } while(Process32NextW(h,ref e)); } }
        finally { CloseHandle(h); } return result;
    }
    public static Counters Read(int pid) { using(var p=Process.GetProcessById(pid)){ var c=new Counters(); c.cb=(uint)Marshal.SizeOf(typeof(Counters)); if(!GetProcessMemoryInfo(p.Handle,ref c,c.cb)) throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error()); return c; } }
}
'@

function Get-Family([int]$RootPid) {
    $inventory = [PhaseCMemory]::Snapshot()
    $rootRow = $inventory | Where-Object { [int]$_.th32ProcessID -eq $RootPid } | Select-Object -First 1
    if (!$rootRow) { return @() }
    $ids = [System.Collections.Generic.HashSet[int]]::new(); [void]$ids.Add($RootPid)
    do {
        $changed=$false
        foreach ($p in $inventory) { if ($ids.Contains([int]$p.th32ParentProcessID) -and $ids.Add([int]$p.th32ProcessID)) { $changed=$true } }
    } while ($changed)
    @($inventory | Where-Object { $ids.Contains([int]$_.th32ProcessID) })
}
function Assert-Root($Process) {
    $actual=(Get-Process -Id $Process.Id -ErrorAction Stop).Path
    if ([IO.Path]::GetFullPath($actual) -ine [IO.Path]::GetFullPath($app)) { throw 'Launched process executable path did not match the selected application.' }
}
function Close-Gracefully([int]$RootPid) {
    $deadline=(Get-Date).AddSeconds(30)
    do {
        $family=@(Get-Family $RootPid)
        if ($family.Count -eq 0) { return $true }
        $rootProc=Get-Process -Id $RootPid -ErrorAction SilentlyContinue
        if ($rootProc -and $rootProc.MainWindowHandle -ne [IntPtr]::Zero) { [void]$rootProc.CloseMainWindow() }
        Start-Sleep -Milliseconds 200
    } while ((Get-Date) -lt $deadline)
    throw 'Graceful process-family cleanup exceeded 30 seconds; no forced termination was attempted.'
}

try {
    if ($Mode -eq 'ColdStart') {
        if ($Launches -ne 10) { throw 'The approved cold-start sample requires exactly 10 launches.' }
        $rows=[System.Collections.Generic.List[object]]::new()
        for ($i=1; $i -le $Launches; $i++) {
            $before=Get-Date; $timer=[Diagnostics.Stopwatch]::StartNew()
            $p=Start-Process -FilePath $app -ArgumentList @('--phase-c-native-views','4','--phase-c-visible-views','4') -WorkingDirectory $root -PassThru
            $deadline=(Get-Date).AddSeconds(30); $title=''
            do {
                Start-Sleep -Milliseconds 50
                Assert-Root $p
                $title=(Get-Process -Id $p.Id -ErrorAction Stop).MainWindowTitle
                if ($title -match '\[native=4; visible=4; configured=4\]') { break }
            } while ((Get-Date) -lt $deadline)
            $timer.Stop()
            if ($title -notmatch '\[native=4; visible=4; configured=4\]') { throw "Launch $i failed to expose a verified four-view window." }
            $rows.Add([pscustomobject]@{launch=$i; started_at=$before.ToString('o'); launch_to_verified_four_view_ms=[Math]::Round($timer.Elapsed.TotalMilliseconds,1); verified_window=$true; close_method='CloseMainWindow'; cleanup_verified=$false})
            [void](Close-Gracefully $p.Id); $rows[-1].cleanup_verified=$true
        }
        $rows | Export-Csv -NoTypeInformation -Encoding utf8 (Join-Path $evidence 'phase-c-cold-start.csv')
        $median=($rows | Measure-Object launch_to_verified_four_view_ms -Average).Average
        [pscustomobject]@{ launches=$rows.Count; median_launch_to_interactive_ms=[Math]::Round($median,1); threshold_ms=4000; threshold_pass=($median -le 4000); all_process_families_closed=(@($rows | Where-Object { !$_.cleanup_verified }).Count -eq 0) } | ConvertTo-Json | Set-Content -Encoding utf8 (Join-Path $evidence 'phase-c-cold-start-summary.json')
    } else {
        if ($DurationSeconds -lt 300 -or $SampleIntervalSeconds -lt 1) { throw 'Four-view idle measurement requires at least 300 seconds and 1-second samples.' }
        $p=Start-Process -FilePath $app -ArgumentList @('--phase-c-native-views','4','--phase-c-visible-views','4') -WorkingDirectory $root -PassThru
        $deadline=(Get-Date).AddSeconds(30); $title=''
        do { Start-Sleep -Milliseconds 100; Assert-Root $p; $title=(Get-Process -Id $p.Id -ErrorAction Stop).MainWindowTitle } while ($title -notmatch '\[native=4; visible=4; configured=4\]' -and (Get-Date) -lt $deadline)
        if ($title -notmatch '\[native=4; visible=4; configured=4\]') { throw 'Four-view idle run did not reach the verified window state.' }
        $rows=[System.Collections.Generic.List[object]]::new(); $previous=@{}; $last=Get-Date
        $sampleCount=[int][Math]::Floor($DurationSeconds/$SampleIntervalSeconds)+1
        for ($i=0; $i -lt $sampleCount; $i++) {
            $now=Get-Date; $family=@(Get-Family $p.Id)
            if ($family.Count -lt 2 -or @($family | Where-Object { [int]$_.th32ProcessID -eq $p.Id }).Count -ne 1) { throw 'Invalid memory sample: process family was absent or unattributed.' }
            $privateWs=0L; $privateBytes=0L; $working=0L; $cpu=0.0; $seen=[System.Collections.Generic.HashSet[int]]::new()
            foreach ($entry in $family) {
                $id=[int]$entry.th32ProcessID; $proc=Get-Process -Id $id -ErrorAction SilentlyContinue; if (!$proc) { continue }
                $m=[PhaseCMemory]::Read($id); $privateWs += [long]$m.PrivateWorkingSetSize.ToUInt64(); $privateBytes += [long]$m.PrivateUsage.ToUInt64(); $working += [long]$m.WorkingSetSize.ToUInt64()
                $cpuNow=$proc.TotalProcessorTime.TotalSeconds
                if ($previous.ContainsKey($id)) { $cpu += [Math]::Max(0,$cpuNow-$previous[$id]) }
                $previous[$id]=$cpuNow; [void]$seen.Add($id)
            }
            if ($privateWs -le 0 -or $privateBytes -le 0 -or $working -le 0 -or $seen.Count -ne $family.Count) { throw 'Invalid memory sample: zero counters or a process disappeared during collection.' }
            $elapsed=($now-$last).TotalSeconds
            $rows.Add([pscustomobject]@{sample=$i; sampled_at=$now.ToString('o'); verified_native_views=4; process_count=$seen.Count; private_working_set_bytes=$privateWs; private_bytes=$privateBytes; working_set_bytes=$working; interval_cpu_percent_all_cores=$(if($i -gt 0){[Math]::Round(100*$cpu/$elapsed/[Environment]::ProcessorCount,3)}else{0}); attribution='Verified launched root executable and recursive Toolhelp32 parent-child process snapshot.'})
            $last=$now
            if ($i+1 -lt $sampleCount) { Start-Sleep -Seconds $SampleIntervalSeconds }
        }
        $rows | Export-Csv -NoTypeInformation -Encoding utf8 (Join-Path $evidence 'phase-c-four-view-idle.csv')
        $summary=[pscustomobject]@{samples=$rows.Count; duration_seconds=$DurationSeconds; private_working_set_mean_bytes=[long](($rows|Measure-Object private_working_set_bytes -Average).Average); private_working_set_peak_bytes=[long](($rows|Measure-Object private_working_set_bytes -Maximum).Maximum); threshold_bytes=1200000000; threshold_pass=([long](($rows|Measure-Object private_working_set_bytes -Maximum).Maximum) -le 1200000000); mean_cpu_idle_percent_all_cores=[Math]::Round((($rows|Measure-Object interval_cpu_percent_all_cores -Average).Average),3); process_family_attribution='Toolhelp32 snapshot, recursive ParentProcessId tree rooted at verified executable path; exact private working set from PROCESS_MEMORY_COUNTERS_EX2.'}
        $summary | ConvertTo-Json | Set-Content -Encoding utf8 (Join-Path $evidence 'phase-c-four-view-idle-summary.json')
        [void](Close-Gracefully $p.Id)
    }
} finally { $env:LOCALAPPDATA=$originalLocal }
