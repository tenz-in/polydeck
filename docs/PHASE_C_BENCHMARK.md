# Phase C reduced benchmark

**Date:** 2026-12-05  
**Status:** Exploratory process-family memory snapshots only. The 2026-12-05 rerun is reduced and reproducible, but it does not satisfy the approved benchmark acceptance criteria.

## Setup

- Windows 11 Home 25H2, build 26200.10075; Intel Core i5-10500H; 16 GiB RAM; display 1920×1080 at 125% scaling.
- Microsoft Edge and WebView2 Runtime: 158.0.4370.45.
- Polydeck+ was built from the pinned Phase C lockfile. Its four child views loaded the bundled `web/site-probe.html` fixture.
- Edge was launched with the same HTML fixture as a file URL, in isolated temporary profiles. No user profile or authentication state was used.
- Each run waited 10 seconds, then captured one private-memory snapshot after a 20-second sample window. The script records process-family PIDs started after each isolated launch.
- System memory use was approximately 76–78% during the rerun. The environment blocks CIM parent-process queries, so process membership is based on executable name and start time, not a verified parent-child tree.

## Observed snapshots

| Requested scenario | New process-family count | Private memory | Status |
|---|---:|---:|---|
| Polydeck+ with four native fixture views | 0 | 0 MiB | **Invalid row.** No qualifying `polydeck-plus` or `msedgewebview2` process was present at sample time; startup/forwarding/exit cause was not established. |
| Edge launch with four ordinary fixture URLs | 10 | 226.5 MiB | Captured process-family sample; four-tab UI state not verified |
| Edge launch with four positioned windows and separate profiles | 30 | 656.8 MiB | Captured process-family sample; window geometry/visibility at sample time not verified |

These are single-run, process-family snapshots. Do not interpret the rows as a product performance ranking. The Polydeck+ sample is invalid; Edge's tab count and simultaneous visibility of four windows were not independently verified. The rows do not measure cold/warm start, CPU, responsiveness, equivalent live website workloads or equivalent authentication states. The 1.2 GB provisional four-view memory ceiling is therefore **not assessed** by these snapshots.

The four-window measurement is retained as a process-family observation only; the comparison is invalid for the requested simultaneously-visible-Edge scenario because actual geometry and visibility were not observed. The ordinary-tab count likewise remains unverified. The initial snapshot values are superseded in the raw CSV by the latest rerun, but remain documented in the prior Phase C notes for traceability.

## Pending comparative measurements

- One- and two-view cases with equivalent Edge tabs and visible windows.
- Cold/warm startup-to-interactive latency and responsiveness.
- Reliable process-tree private memory, including every WebView2 renderer/GPU/network process.
- Idle and active CPU. The initial CPU sampler returned unusable zero/negative deltas and was discarded.
- Verified four ordinary Edge tabs and four simultaneously visible Edge windows.
- Identical live public URLs, equivalent authentication states, repeated trials, and the two-hour stability run.

The raw CSV is [evidence/phase-c-benchmark.csv](evidence/phase-c-benchmark.csv); the runner is [../scripts/phase-c-benchmark.ps1](../scripts/phase-c-benchmark.ps1). The runner intentionally stays inside the workspace and uses a disposable Edge profile under ignored `target/phase-c/`.
