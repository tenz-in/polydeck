# Phase C benchmark

**Status: PARTIAL; comparative result INCONCLUSIVE.** The repaired runner completed nine Polydeck+ fixture trials across one, two and four native views. All nine had verified native view counts, complete non-zero process-family samples, normal Alt+F4 shutdown, a matching Tauri `RunEvent::Exit`, and process-family cleanup. No Edge comparison is available, so these measurements do not establish whether Polydeck is lighter or faster than Edge.

## Reproducible reduced baseline

Runner: [phase-c-benchmark.ps1](../scripts/phase-c-benchmark.ps1). The measured matrix used a 5-second settle, ten one-second samples and three trials per Polydeck view count. It uses the same bundled `web/site-probe.html` fixture in each native child. The app title verifies one, two or four configured and visible native views. The root PID is matched to the exact executable path; descendants are attributed recursively by parent PID and must have been created after the verified root. Committed PID references are aliases, not machine PIDs. The runner rejects zero/missing roots, incomplete samples, zero memory, invalid view counts, failed exit traces and failed process cleanup. It never force-terminates processes.

| Polydeck fixture views | Trials | Mean process-family private bytes | Trial range | Mean working set | Cleanup / `RunEvent::Exit` |
|---:|---:|---:|---:|---:|---:|
| 1 | 3 | 137.4 MiB | 135.8–139.1 MiB | 371.7 MiB | 3/3 pass |
| 2 | 3 | 169.9 MiB | 167.4–171.7 MiB | 436.1 MiB | 3/3 pass |
| 4 | 3 | 251.2 MiB | 246.7–255.6 MiB | 590.5 MiB | 3/3 pass |

These are exploratory application-only fixture measurements. They include Tauri, WebView2 and child runtime processes, not just application code. `Get-Process` CPU deltas rounded to 0.00% across these short idle samples; treat CPU as **INCONCLUSIVE**, not zero. Cold/warm startup, active CPU, responsiveness and website-induced costs were not isolated.

## Shutdown runner correction

An earlier runner sent a posted `SC_CLOSE` message. That produced a destroyed window and `ExitRequested` in some trials without producing `RunEvent::Exit`; it was not equivalent to an actual user close and caused a false shutdown failure. The runner now focuses only a verified owned root window, confirms that the foreground owner is in the test process family, sends Alt+F4, and requires both natural process-family cleanup and the app's matching `run-exit` trace. It sends no input if foreground ownership cannot be verified. Direct UI Alt+F4 also exited normally with one, two and four fixture views. This test did not force-kill or inspect unrelated Edge/WebView2 processes.

The first repeated attempt exposed a process-attribution edge case: a reused parent PID could pull an older test process into a newer family. The runner now excludes descendants created before the verified root process. The final nine-trial matrix passed this corrected attribution check. Earlier rows from zero-process runs, synthetic-close runs, and failed attribution attempts are superseded and are not combined with the final CSV.

## Edge comparison

**PENDING.** The approved comparison distinguishes ordinary Edge tabs from simultaneously visible Edge windows, with verified target and window counts. The isolated Edge calibration profile stopped at its first-run sign-in choice. Your normal Edge profile contains authenticated personal tabs; enabling the DevTools protocol would allow inspection and control of all tabs, so it was not used. A UI-only run against that profile would include unrelated profile processes and cannot meet equivalent workload or process-attribution requirements. No Edge data or comparative conclusion is reported.

## Still pending

- Edge ordinary tabs and simultaneously visible windows for 1, 2 and 4 equivalent fixture views.
- Cold and warm startup comparison, active CPU, interaction responsiveness, and equivalent live website/authentication workloads.
- Exhaustive Phase D benchmark; Phase C's short baseline does not replace it.

## Two-hour fixture stability

The [stability runner](../scripts/phase-c-stability-soak.ps1) completed 121 one-minute samples over 120 minutes with four native fixture views. The app root remained verified, every sample had a nonzero process family, and the test ended through foreground-verified Alt+F4 with both natural process-family cleanup and a matching `RunEvent::Exit`.

| Measure | Result |
|---|---:|
| Mean process-family private bytes | 278,695,970 bytes (265.8 MiB) |
| First 10% mean private bytes | 279,912,107 bytes (267.0 MiB) |
| Final 10% mean private bytes | 278,367,232 bytes (265.4 MiB) |
| Change, final minus first 10% | −1,544,875 bytes (−1.5 MiB) |
| Mean process-family working set | 592,082,013 bytes (564.8 MiB) |
| Mean idle CPU across all cores | 0.0893% (normalized by each measured interval and logical processor count) |
| Samples / process cleanup / exit trace | 121 / PASS / PASS |

This is a four-view local-fixture idle stability result. CPU was recalculated from the raw cumulative per-process CPU counters and measured timestamps; the runner was corrected to divide by actual elapsed seconds and logical processor count. It does not establish stability with live social sites, active scrolling, or authenticated content, and it does not replace the missing Edge comparison.

## Evidence files

- Summary: [phase-c-benchmark.csv](evidence/phase-c-benchmark.csv)
- Per-process memory and alias-based parent attribution: [phase-c-benchmark-processes.csv](evidence/phase-c-benchmark-processes.csv)
- Stability process-family samples: [phase-c-stability-soak.csv](evidence/phase-c-stability-soak.csv)
- Stability summary: [phase-c-stability-soak-summary.json](evidence/phase-c-stability-soak-summary.json)
- Privacy-safe four-view fixture screenshot: [phase-c-fixture-four-column.jpg](evidence/phase-c-fixture-four-column.jpg)
- Runtime evidence ledger: [phase-c-final-blocker-followup-2026-12-05.md](evidence/phase-c-final-blocker-followup-2026-12-05.md)
