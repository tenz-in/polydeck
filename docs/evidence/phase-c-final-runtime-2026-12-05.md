# Phase C Final Runtime Measurements — 2026-12-05

## Scope and environment

Windows 11 Home 25H2, build 26200.10075, x64, Intel Core i5-10500H, 16 GB RAM, 1920×1080 displays at 125% scaling. The disposable probe used four `https://example.com` views and harmless profile markers only. No authenticated profile or account data was opened during these checks.

## Results

| Check | Status | Result and limit |
|---|---|---|
| Disposable probe shutdown | **PASS** | Closed with Alt+F4. The probe executable was absent from the process inventory afterward and `%TEMP%\PolydeckPlus-PhaseC-ExternalProfile` no longer existed. Authenticated Bluesky and Reddit profile roots were not touched. |
| Repeated narrow/full-width transitions | **PASS, geometry behavior** | Windows snap-left produced `native=4; visible=1; configured=4`; maximize restored `native=4; visible=4; configured=4`. Three down/up cycles completed without losing the four configured views. On this 1920-physical-pixel display at 125%, a half-screen snap is nominally 768 logical pixels, below the 900-pixel transition breakpoint; exact client width was not instrumented. |
| Native view visibility and restoration | **PASS, representative** | The selected first HTTPS view remained visible in the narrow state. All four views reappeared on restore; all four external HTTPS marker reports remained intact. |
| Narrow shell chrome fit | **UNRESOLVED, deferred to Phase D1** | At the narrow snapped state, several temporary spike toolbar labels overlapped/clipped. This is not a visual-fit pass. Per the approved adjustment, do not polish the spike UI during Phase C; resolve and verify this issue in D1 — Application Shell and UI/UX. |
| Focus/independent input | **PASS, representative prior evidence** | The previously recorded A/B focus and PageDown checks remained valid; no regression was observed in this resize run. |
| Ten-launch cold-start median ≤4,000 ms | **PENDING / INCONCLUSIVE** | No valid launch sample was recorded. An attempt from the Codex sandbox showed a visible shell but Tauri/WebView2 setup timed out with `0x800705B4`; the utility then waited for normal close and rejected the run. The output CSV is header-only and is not evidence. |
| Four-view idle private working set ≤1,200,000,000 bytes after five-minute settling period | **PENDING** | No valid sample. A source review found the existing `idle4` mode sampled immediately rather than separating a settling period from the measured interval. The mode is now corrected to collect for ten minutes: the first five settle, and the following five are used for the threshold. Only `PROCESS_MEMORY_COUNTERS_EX2.PrivateWorkingSetSize` is acceptable; private bytes and total working set are not substitutes. |
| Four-view active CPU mean ≤35%, final five minutes of a 15-minute workload | **PENDING** | No valid interval was produced. |
| `LOCALAPPDATA` preservation and disposable profile root | **PASS, source/configuration inspection** | The Rust utility reads `LOCALAPPDATA` only to locate its existing lifecycle trace. It obtains disposable profile directories from `PHASE_C_TEST_TEMP_ROOT` (or the OS temp directory if unset) and passes the resulting unique `--phase-c-test-profile-root` to the app. It does not replace or override `LOCALAPPDATA`. Temporary profiles are removed only after successful process-family shutdown. |
| Core security/profile/lifecycle results | **PASS, retained prior evidence** | The accepted external HTTPS shared/isolated marker test, prior shell-boundary negatives, authenticated Bluesky/Reddit restart check, shutdown matrix, and two-hour fixture soak were not repeated. See the earlier evidence ledger and closure review. |

## Cold-start attempt and interpretation

The checked-in Rust utility launched the selected release executable and verified its window/setup trace. The run occurred inside the Codex AppContainer execution environment; WebView2 setup timed out before a valid interactive four-view sample, and the utility did not force-terminate the app. This establishes an execution-environment incompatibility for that attempt, not a repeatable Polydeck startup failure. It also does not establish that ordinary host-side startup meets the threshold. No second failed launch was attempted.

The utility's explicit disposable profile configuration was checked in source. It was not possible to complete a reliable runtime measurement through the current agent shell. No Windows security policy was changed, and no network or security workaround was introduced.

## Exact host-side procedure still required

Use an ordinary, non-elevated Windows PowerShell window opened by the user from Start. Do not change execution policy. From the repository root, set a disposable profile base without changing `LOCALAPPDATA`:

```powershell
Set-Location 'D:\Projekte\Polydeck+'
$env:PHASE_C_TEST_TEMP_ROOT = Join-Path $env:LOCALAPPDATA 'PolydeckPlus\PhaseC-Metrics'
```

Run one mode at a time. The harness launches the fixture app. Close each visible Polydeck window normally with Alt+F4 when requested; never terminate WebView2 or Edge processes. If WebView2 setup again times out, stop that run and retain the error rather than retrying repeatedly.

```powershell
& '.\target\phase-c-final\release\phase_c_metrics.exe' cold-start '.\target\phase-c-final\release\polydeck-plus.exe' '.\docs\evidence\phase-c-cold-start-rust.csv'
```

The cold-start mode runs ten launches and requires a normal Alt+F4 close for each. It writes one row per verified launch and a sibling `.summary.json`; all ten rows must exist before calculating/accepting the median.

```powershell
& '.\target\phase-c-final\release\phase_c_metrics.exe' idle4 '.\target\phase-c-final\release\polydeck-plus.exe' '.\docs\evidence\phase-c-idle4-rust.csv'
```

The corrected Rust mode runs for ten minutes: leave all four fixture views idle for the first five-minute settling period and the following five-minute measurement period. Close the app normally after sampling completes. The summary reports the maximum private working set only for the post-settling measurement rows. Accept only validated process-family `private_working_set_bytes`, not private bytes or total working set.

```powershell
& '.\target\phase-c-final\release\phase_c_metrics.exe' active4 '.\target\phase-c-final\release\polydeck-plus.exe' '.\docs\evidence\phase-c-active4-rust.csv' 900
```

When prompted, press Enter to start the interval, then use the controlled fixture pages for a representative 15-minute sequence of scrolling, navigation, and back/forward throughout the measurement. Close Polydeck normally after collection. Evaluate the mean CPU only over the final five minutes.

Review the raw CSV and accompanying JSON summaries for verified root executable, four-view setup, process-family attribution, complete timestamps, the five-minute idle settling/measurement phases, normal close, and cleanup before updating the decision. Do not commit evidence until it contains no local paths beyond the repository-relative filenames and no personal content.

## Decision

**Technical GO: NO-GO / incomplete.** The profile/security and previous lifecycle results remain accepted; representative narrow/full geometry restoration now passes. The narrow toolbar overlap remains an unresolved D1 UI issue and is not counted as a visual-fit pass or Phase C technical blocker under the owner's approved scope adjustment. The three mandatory local performance thresholds remain unevaluated. No architecture failure or fallback trigger is demonstrated. The five approved Phase D deferrals remain pending, and Phase D implementation remains unauthorized.

## Manual output inspection addendum — 2026-12-06

No tests were launched during this review. In `docs/evidence`, `phase-c-cold-start-rust.csv` exists at 109 bytes and contains only the six-column header. It has zero trial rows and therefore no timestamps, verified windows, process-family counts, normal-close flags, cleanup flags, or median. Its expected summary `phase-c-cold-start-rust.summary.json` is missing.

`phase-c-idle4-rust.csv` and `phase-c-idle4-rust-idle-summary.json` are missing; there is no five-minute settling interval, post-settling private-working-set series, process attribution, or cleanup record to assess. `phase-c-active4-rust.csv` and `phase-c-active4-rust-active-summary.json` are missing; there is no 15-minute workload interval, final-five-minute CPU mean, process attribution, or cleanup record to assess. No alternate `phase-c-*-rust*` results were found in the evidence directory. The header-only cold CSV is retained as invalid attempt evidence. The three thresholds are **PENDING / NOT EVALUABLE**, not measured failures.

The owner accepts the documented three-cycle geometry transitions for Phase C native behavior. The temporary technical spike's toolbar overlap/clipping is unresolved and assigned to Phase D1; this does not mark the visual-fit criterion as passed and does not block Technical GO under the approved scope adjustment.

**Latest gate decision: NO-GO / incomplete only because the three mandatory performance thresholds have no valid result files.** Technical GO cannot be claimed from manual execution alone. No Phase D design is prepared until the criteria for Technical GO are met.
