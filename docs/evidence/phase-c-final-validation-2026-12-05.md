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
