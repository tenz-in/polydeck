# Phase C Final Validation Evidence — 2026-12-05

## Scope and environment

This ledger records the final checks requested under the approved Phase C scope adjustment. Windows 11 Home 25H2, build 26200.10075; x64; Intel Core i5-10500H; 16 GB RAM; 150% scaling. The four-view profile probe loaded only `https://example.com` in disposable WebView2 profiles. No authenticated profile was opened, inspected, or modified.

## Results

| Check | Status | Result |
|---|---|---|
| Shared profile marker | **PASS** | Probe columns A and B used the same harmless localStorage marker on HTTPS. B reported that it could read the marker written in A. |
| Isolated profile marker | **PASS** | Probe columns C and D used a second profile. C reported isolation from A/B; D read the marker from C. |
| Remote privilege boundary | **PASS, existing negative tests** | Prior external-origin checks denied shell-command invocation, local-shell navigation, local-file navigation, popup creation, and geolocation. The marker probe added no privileged IPC. These earlier checks were not repeated in this run. |
| Four native HTTPS views | **PASS** | The visible title state reported `native=4; visible=4; configured=4`, and all four markers were visible. |
| Independent scrolling | **PASS** | Scrolling A changed A's document position while B/C/D remained at their previous positions. A later PageDown in B moved B independently. |
| Keyboard focus across columns | **PASS, representative** | Clicking A and pressing PageDown moved A; clicking B and pressing PageDown moved B independently. |
| Disposable profile cleanup | **PENDING final instance** | The first marker-probe run exited normally and its test profile was removed. A later geometry-only instance is minimized and awaiting normal close; its profile must stay in place until WebView2 exits. |
| Window resize and narrow transition | **PENDING** | Attempts to drag the window border and use maximize/restore did not yield a reliable measured client-width transition. Do not count the code threshold or visual layout as proof of automatic `<900 px` behavior. |
| Bluesky/Reddit authentication persistence | **PASS, prior manual evidence** | Earlier manual sign-ins remained available after normal application restarts. No credential, cookie, token, or account-modifying action was used in this validation. |
| 10-launch cold-start median ≤4 s | **PENDING / INCONCLUSIVE attempt** | The initial Rust runner attempt produced no valid sample. It overrode `LOCALAPPDATA`, and WebView2 setup failed with `0x800705B4` while creating a child view. The header-only CSV is not a measurement and is rejected. The runner was corrected to pass a disposable profile root as an explicit test-only argument and compiled; the 10-launch series remains unrun. |
| Four-view private working set ≤1.2 GB after 5 min | **PENDING** | No valid sample. The required metric is `PROCESS_MEMORY_COUNTERS_EX2.PrivateWorkingSetSize`; private bytes and total working set are not substitutes. |
| Active CPU mean ≤35% in final 5 min | **PENDING** | No valid 15-minute active interval. |
| Lifecycle shutdown and two-hour fixture stability | **PASS, prior evidence** | The previously successful 1/2/4-view nine-trial close matrix and two-hour four-view fixture soak were not repeated. See [Phase C closure review](../PHASE_C_CLOSURE_REVIEW.md) and [stability samples](phase-c-stability-soak.csv). |
| Full Edge comparison | **PENDING, approved Phase D deferral** | Must distinguish ordinary Edge tabs from simultaneously visible Edge windows and use equivalent workload, authentication state, test duration, and hardware. |
| Bluesky custom feed, extended narrow use, broad ordinary-site auth, exhaustive live performance | **PENDING, approved Phase D deferrals** | These are retained requirements and are not represented as passed. |

## Reproduction notes

1. Build the locked Windows release binaries: `cargo build --locked --release --bin polydeck-plus --bin phase_c_metrics`.
2. The benchmark runner launches the exact selected application image, sets four-view arguments, supplies a unique disposable profile root with `--phase-c-test-profile-root`, verifies the root image and four-view setup trace, and derives the process family from a Toolhelp32 PID/parent snapshot with creation-time checks.
3. The runner rejects zero or incomplete process-family samples. It reads `PrivateWorkingSetSize` from `PROCESS_MEMORY_COUNTERS_EX2`; CPU is sampled using process kernel+user time over the actual interval, normalized by logical processors, and the active decision uses only the approved final 300 seconds.
4. The runner waits for a normal UI close and matching close/exit traces. It does not force-terminate the app or its WebView2 children. The temporary profile is removed only after verified process-family exit.
5. The first run failed before a valid benchmark; the corrected runner has not yet produced threshold evidence. Do not treat build success as runtime validation.

The privacy-safe [four-column fixture screenshot](phase-c-fixture-four-column.jpg) is retained. The marker overlays were reviewed live, but a new screenshot file was not captured. No authenticated feed screenshot is stored.

## Exit assessment

**Technical GO: NO-GO / incomplete.** Core external profile isolation, representative column input/scrolling, existing shell security negatives, and prior lifecycle results pass. Resize/narrow geometry and all three retained local resource thresholds remain pending. No architecture failure is demonstrated; keep Rust/Tauri/WebView2.

**Product GO: PENDING.** The approved Phase D validations remain outstanding. Phase D implementation is not authorized. A Phase D detailed design is conditional on Technical GO and is therefore not issued at this gate.

## Final runtime addendum — 2026-12-05

This addendum supersedes the earlier pending resize and probe-cleanup rows above. It retains the approved Phase C criteria and Phase D deferrals.

| Check | Status | Reproducible result |
|---|---|---|
| Disposable external-profile probe close | **PASS** | Normal Alt+F4; no probe executable remained in the process inventory; the disposable external-profile directory was absent afterward. Authenticated profile directories were untouched. |
| Repeated resize/narrow/restore | **PASS, representative geometry** | Three Windows snap-left/maximize cycles. Narrow state reported `native=4; visible=1; configured=4`; restored state reported `native=4; visible=4; configured=4`. The selected external HTTPS site remained visible. At 1920 physical pixels and 125% scaling, snap-left is nominally 768 logical pixels; client dimensions were not directly instrumented. |
| Narrow chrome visual fit | **UNRESOLVED, deferred to Phase D1** | Several temporary spike shell toolbar labels overlapped/clipped in the narrow snapped state. This is not a passed visual-fit test and is assigned to D1 — Application Shell and UI/UX. |
| 10-launch cold-start median ≤4,000 ms | **PENDING / INCONCLUSIVE** | One agent-sandbox attempt ended in WebView2 setup timeout `0x800705B4` before a valid row. No repeat launch was attempted. Header-only CSV is invalid. |
| 4-view idle private working set ≤1,200,000,000 bytes after settling | **PENDING** | The Rust mode was corrected to collect 600 seconds, with the first 300 seconds marked as settling and the threshold computed over only the following 300 seconds. Host-side runtime evidence is still required. |
| Active CPU mean ≤35%, final 300 seconds of a 900-second four-view workload | **PENDING** | No valid sample. |
| Harness profile isolation | **PASS, source inspection** | Set `PHASE_C_TEST_TEMP_ROOT` to a disposable parent. Rust creates unique per-run profiles and passes `--phase-c-test-profile-root`; it does not set or replace `LOCALAPPDATA`. |

See [the final runtime measurement record](phase-c-final-runtime-2026-12-05.md) for the exact command sequence, required normal closes, and acceptance checks. All previous security, authentication-persistence, lifecycle, shutdown and two-hour stability results remain accepted without repetition.

**Final Technical GO: NO-GO / incomplete.** The cold-start, post-settling private-working-set and active-CPU thresholds remain unmeasured. The owner accepts native geometry transition/restoration; the toolbar overlap is assigned to Phase D1 and is not a passed visual-fit result. No architectural failure is demonstrated; retain the pinned architecture. **Product GO remains pending.** The five approved Phase D validations remain pending, and Phase D implementation is unauthorized.

## Manual measurement output inspection — 2026-12-06

No tests were launched while inspecting the user's existing files. The cold-start CSV contains only its header and no valid trial rows; `phase-c-cold-start-rust.summary.json` is absent. The idle CSV and `phase-c-idle4-rust-idle-summary.json` are absent. The active CSV and `phase-c-active4-rust-active-summary.json` are absent. No alternate `phase-c-*-rust*` measurement outputs were found in this evidence directory.

Thus no run has usable timestamps, four-view verification, process attribution, normal-close/cleanup evidence, or performance values. Cold-start median, idle private working set, and final-five-minute active CPU are all **PENDING / NOT EVALUABLE**; none is a demonstrated threshold failure. The available files do not establish cleanup for the manual runs. The cold-start header-only CSV is retained as invalid evidence.

Per the approved UI scope adjustment, the three successful geometry transitions satisfy the Phase C native view switching/restoration check. The temporary spike toolbar overlap/clipping remains an unresolved D1 UI issue, not a visual-fit pass. **Technical GO remains NO-GO / incomplete because all three mandatory performance results are missing.** Phase D design preparation remains conditional on Technical GO and is not started.
