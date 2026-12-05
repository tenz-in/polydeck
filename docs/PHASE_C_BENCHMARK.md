# Phase C reduced benchmark

**Date:** 2026-12-05  
**Status:** Exploratory memory snapshots only. These data do not satisfy the approved benchmark acceptance criteria.

## Setup

- Windows 11 Home 25H2, build 26200.10075; Intel Core i5-10500H; 16 GiB RAM; display 1920×1080 at 125% scaling.
- Microsoft Edge and WebView2 Runtime: 158.0.4370.45.
- Polydeck+ was built from the pinned Phase C lockfile. Its four child views loaded the bundled `web/site-probe.html` fixture.
- Edge was launched with the same HTML fixture as a file URL, in isolated temporary profiles. No user profile or authentication state was used.
- Each run waited 10 seconds, then captured one private-memory snapshot after a 20-second sample window. The script records process-family PIDs started after each isolated launch.
- System memory use was 85% during the run. The environment blocks CIM parent-process queries, so process membership is based on executable name and start time, not a verified parent-child tree.

## Observed snapshots

| Requested scenario | New process-family count | Private memory | Status |
|---|---:|---:|---|
| Polydeck+ with four native fixture views | 16 | 359.8 MiB | Captured; process-tree total not verified |
| Edge launch with four ordinary fixture URLs | 11 | 251.4 MiB | Captured; four-tab UI state not verified |
| Edge launch with four positioned windows and separate profiles | 33 | 739.0 MiB | Captured; CUA window inventory did not expose the benchmark windows, so simultaneous visibility is unverified |

These are single-run, process-family snapshots. Do not interpret the rows as a product performance ranking. In particular, the app and Edge URL load modes, window visibility, process ancestry, and startup/authentication conditions were not all independently verified. The 1.2 GB provisional four-view memory ceiling is therefore **not assessed** by these snapshots.

The four-window measurement is retained as a process-family observation only; the comparative row is invalid for the requested simultaneously-visible-Edge scenario. CUA did not expose those separate-profile windows, so they may not have been rendered as visible windows. The ordinary-tab count likewise remains unverified.

## Pending comparative measurements

- One- and two-view cases: the benchmark runner still launches all four children and compares a 1/2-column display state with Edge tabs. The spike now has close/restore controls, but they have not been exercised reliably in the native host or incorporated into the benchmark runner.
- Cold/warm startup-to-interactive latency and responsiveness.
- Reliable process-tree private memory, including every WebView2 renderer/GPU/network process.
- Idle and active CPU. The initial CPU sampler returned unusable zero/negative deltas and was discarded.
- Verified four ordinary Edge tabs and four simultaneously visible Edge windows.
- Identical live public URLs, equivalent authentication states, repeated trials, and the two-hour stability run.

The raw CSV is [evidence/phase-c-benchmark.csv](evidence/phase-c-benchmark.csv); the runner is [../scripts/phase-c-benchmark.ps1](../scripts/phase-c-benchmark.ps1). The runner intentionally stays inside the workspace and uses a disposable Edge profile under ignored `target/phase-c/`.
