# Phase C benchmark

**Status: INCONCLUSIVE.** One valid Polydeck single-view fixture sample was captured. Graceful application cleanup failed, so the runner stopped before collecting the Edge tab and visible-window comparison matrix. No comparative performance conclusion is reported.

## Superseded invalid baseline

The earlier exploratory run recorded zero qualifying Polydeck processes and unverified Edge tab/window counts. Those measurements remain invalid and are not combined with the current sample.

## Reduced methodology

Runner: [phase-c-benchmark.ps1](../scripts/phase-c-benchmark.ps1). The approved reduced run used a 5-second settling period, ten one-second samples and one trial per scenario. The complete matrix is 1, 2 and 4 views for Polydeck+, Edge ordinary tabs and simultaneously visible Edge windows.

Each workload uses the same bundled `web/site-probe.html` fixture. Polydeck launches the requested view count through its Phase C-only argument and verifies the native title. Edge uses isolated disposable profiles. CDP reports the actual page target count; separate-window cases must also show one visible, unminimized window per browser profile. Process attribution uses the exact executable path, the verified root PID, recursive `Win32_Process.ParentProcessId` relationships and the unique DevTools port for each Edge browser root. The Edge `Start-Process` PID is recorded separately because it can be a transient launcher. The runner rejects missing roots, zero memory, incomplete samples, incorrect page/window counts and failed cleanup. It requests graceful window/browser closure and never force-terminates a process.

Committed raw evidence retains PIDs, parent PIDs, process names, counts, timestamps and measurements. Machine-specific paths and full command lines are redacted. The local script verifies them before writing the anonymised record. No personal Edge profile or authenticated social feed is used in this benchmark.

## Captured sample

| Scenario | Samples | Attributed process count | Mean private bytes | Peak private bytes | Mean working set | Memory change | CPU |
|---|---:|---:|---:|---:|---:|---:|---:|
| Polydeck, 1 view | 10 × 1 s | 17 | 391,466,598 | 404,602,880 | 981,585,920 | −15,769,600 | 0% reported |

The app window was verified at one configured and visible view. The process tree and root executable path matched. However, the process remained alive more than 30 seconds after the window closed and after the runner's graceful close request. The sample is retained as a **partial single-application measurement with cleanup FAIL**; it is not a complete benchmark scenario and cannot support a comparison.

## Still pending

- Edge ordinary-tab counts for one, two and four tabs.
- Edge simultaneously visible windows for one, two and four windows.
- Polydeck two- and four-view scenarios.
- Repeat trials, cold/warm startup, active workload CPU and interaction responsiveness.
- Process cleanup pass for all applications.
- The exhaustive Phase D benchmark and long-duration stability run.

The benchmark fixture does not represent live authenticated Bluesky/Reddit pages and cannot isolate site-specific network, media or script costs. These resource figures include the application/runtime processes plus the controlled fixture. Do not treat the single sample as an app-versus-Edge result.

## Evidence files

- Summary: [phase-c-benchmark.csv](evidence/phase-c-benchmark.csv)
- Per-process measurements and parent attribution: [phase-c-benchmark-processes.csv](evidence/phase-c-benchmark-processes.csv)
- Privacy-safe fixture screenshot: [phase-c-fixture-four-column.jpg](evidence/phase-c-fixture-four-column.jpg)
- Runner: [phase-c-benchmark.ps1](../scripts/phase-c-benchmark.ps1)
- Runtime evidence ledger: [phase-c-runtime-validation-2026-12-05.md](evidence/phase-c-runtime-validation-2026-12-05.md)
