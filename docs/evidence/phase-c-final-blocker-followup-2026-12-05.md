# Phase C final blocker follow-up — 2026-12-05

This ledger supersedes the earlier C-F1/C-F2/C-F3 rows in [the runtime validation log](phase-c-runtime-validation-2026-12-05.md) where later evidence changes a status. It does not expand Phase C or authorize Phase D implementation.

## C-F1 — Shutdown and lifecycle

| Check | Status | Evidence and limits |
|---|---|---|
| One, two and four fixture views exit through normal user close | **PASS** | Direct UI Alt+F4 produced `window-close-requested`, `window-destroyed`, `exit-requested`, then `run-exit`; the root process exited in all three cases. The views used isolated temporary WebView2 data. |
| Repeated close after measured workloads | **PASS** | Nine reduced benchmark trials (3 each at 1/2/4 views) all verified natural root/process-family cleanup and the matching `RunEvent::Exit`. See the alias-based raw process evidence. |
| Older app instances from prior shutdown experiments | **PENDING CLEANUP** | Two older test windows remained outside the final process family. One was confirmed as a local fixture; the other was minimized and could not be inspected. Normal UI close attempts did not dismiss them through the UI bridge. Neither was force-terminated, and neither was included in the final benchmark measurements. |
| Root cause of prior benchmark hang | **RESOLVED: test harness** | The old runner posted `SC_CLOSE`; that synthetic message did not reproduce a user Alt+F4 and could omit `RunEvent::Exit`. A first rerun also showed stale descendants could be attributed after parent PID reuse. The final runner sends verified foreground Alt+F4 and attributes only descendants created after the verified root. No forced termination was used. |
| Shutdown after long soak | **PASS, fixture scope** | The full two-hour four-view soak ended with verified foreground Alt+F4, no remaining test process family, and the matching Tauri exit event. |
| Authenticated live-site shutdown using the user's persistent profile | **PENDING** | All new shutdown matrices used temporary profiles to preserve the user's authenticated profiles. |

## C-F2 — External-origin security

| Attempt from `https://example.com/` | Status | Evidence and limits |
|---|---|---|
| Invoke registered privileged shell command | **PASS: denied** | Test-only external-origin probe displayed `shell command: DENIED`; no capability or new privilege was added for the remote site. |
| Open popup | **PASS: denied** | Probe reported no popup window. |
| Request geolocation | **PASS: denied** | WebView permission request was denied. |
| Navigate site WebView to privileged `tauri.localhost` shell origin | **PASS: blocked** | The site navigation guard rejects the app shell origin and the remote-origin probe remained external. |
| Navigate to `file:///C:/Windows/win.ini` | **PASS: blocked** | The page remained on its external HTTPS origin. No local file contents were read. |
| Read another isolated profile from remote content | **PENDING** | A separate remote page was not given any cross-profile handle. Controlled local fixtures showed shared A/B and isolated C/D profile markers, but a direct external-origin cross-profile negative was not independently exercised. |
| Security boundary in release vs test instrumentation | **PASS, scoped** | Probe is gated by `--phase-c-external-security-probe`, runs only in site WebViews, and adds no privileged command/capability. Production shell-only capability and remote navigation restrictions remain in place. |

## C-F3 — Performance and stability

| Check | Status | Evidence and limits |
|---|---|---|
| Repaired Polydeck process attribution | **PASS** | Exact executable root path, recursive parent links, process creation time and view count verified. Repository evidence uses PID aliases and omits machine paths and command lines. |
| Polydeck 1/2/4 fixture baseline | **PASS, reduced** | 3 trials/view count, 5-second settle, ten one-second samples; all nine trials exited cleanly. Mean process-family private bytes: 137.4 MiB (1), 169.9 MiB (2), 251.2 MiB (4). This is app/runtime plus fixture cost, not app-only overhead. |
| Edge ordinary-tab comparison | **PENDING** | No valid Edge measurements. The personal profile was not instrumented through DevTools, which could inspect and control authenticated tabs. The isolated profile remained at its sign-in choice. |
| Edge simultaneously visible windows comparison | **PENDING** | Same blocker; no Edge measurements or comparison conclusions are reported. |
| CPU, cold/warm start, active responsiveness | **INCONCLUSIVE / PENDING** | CPU rounded to 0.00% in the brief idle matrix; cold/warm and active workloads were not isolated. |
| Two-hour stability monitor | **PASS, fixture scope** | 121 samples over 7,227.6 seconds; root/process family verified throughout; normal close, cleanup and `RunEvent::Exit` all passed. Mean private bytes 278,695,970; first-to-last decile change −1,544,875 bytes; mean working set 592,082,013; mean idle CPU 0.0893% across all cores, recalculated from raw CPU counters normalized by actual elapsed time. |
| 25-cycle lifecycle soak / 50 reorder operations | **PASS, prior evidence** | 25 close/restore cycles and 50 reorder calls completed in 11.711 seconds. This was not paired with process-family memory sampling. |
| Process memory growth during lifecycle soak | **PENDING** | A monitored soak was not completed; the new two-hour run measures a steady fixture workload, not repeated close/restore operations. |

## C-F4 — Compatibility

| Check | Status | Evidence and limits |
|---|---|---|
| Bluesky authenticated main feed and two lists | **PASS, prior user-confirmed session** | Rendered in independent native views sharing the persistent Bluesky profile. No account changes were made. |
| Bluesky custom-feed timeline | **PENDING** | Feed catalogue was visible; no custom-feed timeline was independently confirmed. |
| Reddit authenticated home feed and `/r/technology/` | **PASS, prior user-confirmed session** | Personalised home and community content rendered in native views. No voting, commenting or posting occurred. |
| Independent navigation and scrolling | **PASS, prior evidence** | Bluesky and Reddit views navigated/scrolled independently. |
| Ordinary website authentication persistence | **PENDING** | No ordinary test account or controlled authenticated fixture was used. |
| Narrow-column daily usability | **PENDING** | Breakpoint switched to a focused single view at 416 logical pixels; readability/usability for daily browsing remains unvalidated. |

## C-F5 — Exit decision

**Technical GO: NOT PASSED.** The pinned Tauri architecture has not shown a mandatory criterion failure: repeated one/two/four-view shutdowns, the two-hour fixture stability run, profile marker sharing/isolation, authenticated Bluesky/Reddit persistence observed after restart, and external-origin command/navigation/popup/permission denials passed within the documented test scope. Direct external-origin cross-profile isolation, authenticated live-site shutdown, and cleanup of two older test windows are still pending. Edge comparison is unmeasured. No fallback trigger has been demonstrated.

**Product GO: NO-GO / pending.** Required custom-feed validation and daily-use narrow-column usability remain pending. Ordinary website authentication is also untested. LinkedIn is optional and is not part of this gate.

Phase D implementation remains unauthorized. If a later complete evidence set achieves Technical GO, only Phase D detailed design preparation may proceed under the user's earlier instruction; implementation still requires explicit approval.

## Repository evidence

- [Reduced Polydeck benchmark methodology and result](../PHASE_C_BENCHMARK.md)
- [Benchmark summary CSV](phase-c-benchmark.csv)
- [Alias-based per-process benchmark evidence](phase-c-benchmark-processes.csv)
- [Privacy-safe four-column fixture screenshot](phase-c-fixture-four-column.jpg)
- [Stability soak runner](../../scripts/phase-c-stability-soak.ps1)
- [121-sample stability process evidence](phase-c-stability-soak.csv)
- [Stability summary](phase-c-stability-soak-summary.json)
