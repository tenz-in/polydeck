# Phase C benchmark

**Status: PENDING.** The earlier process-family snapshots are invalid for comparison. The repaired runner has passed PowerShell syntax parsing only; it has not yet produced a validated runtime sample. No performance conclusion is reported.

## Previous invalid baseline

The earlier exploratory run recorded zero Polydeck+ processes and zero bytes, 10 Edge processes / 226.5 MiB for requested ordinary tabs, and 30 Edge processes / 656.8 MiB for requested windows. The Polydeck row was invalid because process ownership was not verified. Edge tab count, window visibility and geometry were not verified. These figures are retained only for traceability and must not be compared or averaged with future results.

## Repaired reduced methodology

Runner: [phase-c-benchmark.ps1](../scripts/phase-c-benchmark.ps1). Default reduced run uses an 8-second settle, 12 seconds of one-second samples and three trials. It covers 1, 2 and 4 visible views for Polydeck+, Edge ordinary tabs, and separate simultaneously visible Edge windows. `-SkipEdge` is only a diagnostic option and cannot produce a comparative result.

All three applications render the same bundled `web/site-probe.html` workload. Polydeck opens it in its native child WebViews. Edge uses a fresh disposable profile per trial/scenario, a dedicated local DevTools port to count page targets, and either one ordinary window with N tabs or N separate windows. The script verifies that the launched Edge or Polydeck PID still exists and that its executable path matches the expected binary. It follows `Win32_Process.ParentProcessId` recursively to form the process family; each sample stores root PIDs, child PIDs, parent PIDs, executable paths, command lines, private memory, working set and cumulative CPU counters. It rejects a zero process family, missing root, zero memory, incomplete sample series, incorrect target count, or invalid window state. Owned windows are closed gracefully, then their captured family PIDs are checked for cleanup. The runner never force-terminates a process.

Polydeck's local Phase C-only `--phase-c-visible-views 1|2|4` argument selects the initial visible view count. The app window title reports both configured and actually visible views, including the narrow-window fallback. This does not add a Tauri command or remote-web capability. Edge ordinary tabs are verified by local DevTools page target count. Edge window cases use separate profiles/ports, and each window must have a visible, unminimized top-level handle with nontrivial measured bounds. Raw window rectangles and process attribution are retained in the CSV evidence.

### Metrics

- Startup-to-verified-window time where the UI/window state can be observed.
- Per-second process-family private bytes, working-set bytes and CPU deltas.
- Average and peak private memory, start-to-end memory growth, average CPU percent normalized across logical processors, and average process count.
- Actual root PID and executable path, recursive parent-child attribution and actual view/tab/window counts.
- Graceful process-family cleanup and runner failures.

The runner currently does **not** measure interaction latency or active-CPU workload; those remain pending. Cold/warm startup classification must be based on distinct trial conditions (first launch after a clean machine cache versus repeated same-session launch) and is not yet labeled or claimed by the current raw output. A two-hour stability run is deferred; no short sample substitutes for it.

## Comparability limits

The reduced controlled fixture run is anonymous and designed to compare equivalent rendered document content. It is not a live Bluesky/Reddit workload benchmark, does not account for authenticated sessions, and cannot isolate site-specific media/network costs. The local app and Edge use distinct browser engines/runtime processes, so process-family totals include their respective rendering/runtime overhead plus the fixture. Website-induced CPU/memory should be separated by recording both the idle app shell baseline and the same active fixture workload before interpreting per-site costs. No comparative conclusion is permitted until all 1/2/4 cases, view/tab/window counts, all trials, process attribution, evidence files and stability checks pass review.

Before running, close any existing Polydeck window. The runner rejects an already-running app to avoid launch forwarding and ambiguous profile ownership. It does not require or read personal Edge profiles. If a host policy blocks process inventory, local DevTools, or owned-window verification, the run fails closed and records no valid sample; do not loosen host security to make it pass.

## Evidence files

- Summary trials: [phase-c-benchmark.csv](evidence/phase-c-benchmark.csv)
- Per-process raw samples and attribution: [phase-c-benchmark-processes.csv](evidence/phase-c-benchmark-processes.csv)
- Runner: [phase-c-benchmark.ps1](../scripts/phase-c-benchmark.ps1)

Current evidence status: prior CSV is marked **invalid/superseded** until the repaired runner completes. Repaired output and comparative conclusions are **PENDING**.
