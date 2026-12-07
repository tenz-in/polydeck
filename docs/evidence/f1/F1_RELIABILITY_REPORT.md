# F1 — Product Foundation and Reliability Review

**Status:** F1 review package prepared; F1 exit gate remains open  
**Approval:** Phase E Option B and Windows-only Phase F authorized 2026-12-07  
**Scope:** Windows desktop only; no Phase F2 work started  
**Build:** `target/release/polydeck-plus.exe` (release build)

## Decision and status

The owner approved conditional PoC closure and Windows-only Phase F product development. The PoC is conditionally closed; this is not Full Technical GO, Product GO, or production-release approval. F1 added privacy-safe startup-stage instrumentation, improved natural shutdown measurement, and a small same-configuration/profile instance guard. The current evidence does not close F1: the original startup target remains missed, owner profile-restart checks and an actual competing-process UI check remain pending, and the earlier shutdown long tail remains unexplained.

## Startup review

### Before F1

The approved cold-start result remains seven valid launches with a median of **8,619 ms**, against the unchanged **≤4,000 ms** median target. The sample was incomplete and already could not pass with only three additional values. No stage data existed to isolate the startup cost. The app creates the shell first and then creates initial website views sequentially.

### F1 instrumented run

One release build was started by the existing Rust metrics harness using four local fixture pages and disposable configuration, cache and WebView2 profile roots. It reached a verified four-view native-ready window in **7,350 ms**. This single fixture run is diagnostic; it is not a replacement for ten valid cold-start trials and does not meet or waive the original threshold.

| Stage | Duration / elapsed observation |
|---|---:|
| Browser profile root ready | 0 ms (below timer resolution) |
| Config load and recovery | 0 ms (below timer resolution) |
| Instance locks acquired | 0 ms (below timer resolution) |
| Native window build | 39 ms |
| Shell WebView build | 746 ms |
| First website WebView build | 5,740 ms |
| Website WebView builds 2–4 | 287 ms / 224 ms / 198 ms |
| Initial geometry application | 19 ms |
| Fixture launch to verified native-ready | 7,350 ms |
| Final fixture page content-ready event | 7,404 ms from app process-start marker |

The per-stage clock begins in the app process while harness launch timing begins before process creation, so those elapsed origins differ by process-launch overhead. The first website WebView/profile initialization is the demonstrated dominant stage. Config loading, window creation and geometry are not meaningful bottlenecks in this run. The current architecture's first-view initialization may include WebView2/profile environment creation; separating those sub-costs would require further instrumentation. No speculative concurrency or ownership redesign was introduced. The instrumented release run was already faster than the historical median, but the runs differ in conditions and sample size; **no before/after performance improvement is claimed**.

The privacy-safe event sample is available as [startup-stage-timings.csv](startup-stage-timings.csv). It contains only a synthetic run label, elapsed timings, event names, view ordinals and view kind—no URLs, titles, paths, profile IDs or page/authentication data.

## Shutdown and process-family handling

The metrics harness now observes fresh Toolhelp process snapshots every 200 ms and matches each attributed process by PID and creation time. It records the close event, app exit event, last-live observation, first all-absent observation and active family membership. Terminated process handles are not counted as live. It records the 30-second acceptance point, continues passive observation to a five-minute natural-exit bound, and never force-terminates a process. A late natural exit remains a threshold failure; missing traces or process-query failures remain inconclusive.

Two current four-view fixture runs reached normal close and Tauri exit traces. Their original attributed families were absent at **1,664 ms** and **1,666 ms** after the close trace, within the existing 30-second observation threshold. Both used disposable roots; cleanup happened after the harness observed the family absent. These focused passes establish that clean, rapid shutdown is possible in this environment; they do not erase the earlier D6 observation where all original process IDs were absent at a 285.1-second follow-up but exact exit times were not captured. No shutdown code change is justified by the two current runs, and no cause for the earlier long tail is established.

Continuous raw process attribution includes machine-local PIDs and image paths, so it stays under ignored `target/` output and is not committed. Only the sanitized aggregate durations above are published.

## Duplicate-instance and profile-conflict protection

A Windows named-mutex guard now acquires stable locks for the canonical workspace configuration path and the selected WebView2 profile root before configuration is read or views are created. If either resource is already held, the second app instance shows a concise notice and exits normally. Mutexes are released by RAII when the app returns or initialization fails. The lock names contain only a stable path hash; they do not expose path text.

The Windows unit regression verifies that a duplicate configuration or duplicate profile root is rejected and that a subsequent acquisition succeeds after guard drop. It passes as part of the automated suite. A simultaneous second process and visible notice were not runtime-tested; that remains pending. The guard does not inspect, copy, reset or delete profile data. Existing persistent profile behavior and login survival are still owner-verification items.

## Workspace compatibility and local diagnostics

Existing configuration schema validation, migrations, atomic-write and recovery tests remain unchanged and pass. The guard prevents two app roots from concurrently writing a shared configuration. No configuration schema migration or new profile storage location was introduced.

Startup CSV diagnostics contain event timing metadata only, are stored locally, and rotate at 256 KiB to one previous file. Test runs can select an explicit diagnostics root. Diagnostics are not committed for owner data; the committed sample is a sanitized local-fixture trace. No RSS path or personal browsing content was used.

## Verification

- `cargo fmt --all` — PASS.
- `cargo test --locked --offline` — PASS, 21 tests total (20 application tests and one metrics process-attribution test). Includes the duplicate config/profile mutex test.
- `cargo build --release --locked --offline --bin polydeck-plus --bin phase_c_metrics` — PASS.
- Disposable 4-view fixture startup, shell/window geometry readiness, and normal Alt+F4 close — PASS on two runs. One run retained stage timing output; the other provided a shutdown timing repeat.
- Process-family natural absence and disposable profile-root cleanup — PASS on both runs, observed at 1.664/1.666 seconds after close.
- Simultaneous competing app process, owner profile access, authenticated restart persistence — PENDING; no personal profile was opened for these tests.
- All four-second cold-start trials, active CPU workload, Edge comparison, workspace-switch resource measurements and comprehensive one/two/four-view lifecycle matrix — PENDING under the original acceptance ledger.

## F1 acceptance and remaining limitations

| Area | Result |
|---|---|
| Startup instrumentation | **PASS** for the requested stage coverage on a four-view local fixture. |
| Startup target | **NOT MET / PENDING repeat:** historical 8,619 ms median; the new 7,350 ms single fixture run is diagnostic only. The 4,000 ms criterion is unchanged. |
| Bottleneck isolation | **PASS:** first website WebView build is the measured dominant cost at 5,740 ms in one run. Safe optimization opportunity identified; no low-risk measured correction implemented yet. |
| Shutdown | **PARTIAL:** two clean 1.664/1.666 s runs; historical long-tail observation unresolved. |
| Duplicate protection | **PASS** unit behavior; **PENDING** competing process/user-visible host behavior. |
| Workspace compatibility | **PASS** automated schema/recovery/migration tests. |
| Persistent owner authentication | **PENDING** manual owner validation. |
| Release build | **PASS:** `target/release/polydeck-plus.exe`. |
| F1 gate | **OPEN.** No F2 implementation begins under this report. |

## F1 exit recommendation

Keep F1 open for a focused first-WebView startup mitigation review, a disposable two-process conflict check, and owner confirmation of authenticated profile persistence. Do not broaden this into another open-ended investigation. Before production acceptance, retain the original ten-launch cold-start target, representative CPU threshold, Edge comparison, lifecycle matrix, security regression and product criteria. Full Technical GO and Product GO remain outstanding.
