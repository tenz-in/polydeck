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

### Pinned WebView2 initialization path

Source review used the repository's exact locked versions: Tauri 2.13.0, Tauri runtime-wry 2.13.0 and Wry 0.58.2. In Wry 0.58.2, child creation calls `CoInitializeEx`, creates the native child HWND, and if no environment was supplied calls `CreateCoreWebView2EnvironmentWithOptions`; it waits for completion via `webview2_com::wait_with_pump`. The pinned `WebviewBuilder` has no public method to create an environment before any WebView exists. It does expose `Webview::environment()` and `WebviewBuilder::with_environment()` on Windows; the latter is behind Tauri's `unstable` child-WebView API feature.

The existing shell does not set the website profile data directory. Website child views use the same explicit data directory and Wry environment defaults; the profile identifier is converted by Tauri runtime-wry to a WebView2 named profile separately from environment creation. Therefore the shell environment cannot safely be borrowed for website columns under the current data-directory arrangement. Website columns could safely reuse an environment retrieved from their first compatible website WebView, because they share the same UDF and options while retaining distinct named profiles. This is a documented supported mechanism, but it only removes repeated environment-object creation for later views; it cannot avoid the first environment/process startup cost. Later views already take 198–287 ms in the available trace, so no code change was justified without a comparative runtime improvement. No async prewarm, parallel creation or profile migration was attempted.

Microsoft documents first WebView2 creation as a common cold-start cost because the browser processes and disk caches start then; it recommends environment reuse with consistent parameters. It also documents that multiple profiles can remain isolated under one user data folder. Relevant references: [WebView2 performance guidance](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/performance), [process model](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/process-model), [multi-profile support](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/multi-profile-support), and the pinned [Tauri WebviewBuilder API](https://docs.rs/tauri/2.13.0/tauri/webview/struct.WebviewBuilder.html) / [Webview API](https://docs.rs/tauri/2.13.0/tauri/webview/struct.Webview.html).

The four-view readiness timer includes setup and profile creation. Tauri runs setup from its runtime Ready event before dispatching the next Tauri run event; Wry's environment wait pumps Win32 messages, but this source fact alone does not prove that shell controls remain actionable during that wait. A short host-side shell-interaction-during-first-view test is still required before claiming improved perceived responsiveness.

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

F1's full acceptance remains **OPEN**: the ≤4,000 ms cold-start median is not met, simultaneous conflict behavior and authenticated-session persistence remain unverified, and the new shutdown observations are inconclusive. Nevertheless, **conditional progression to F2 is justified as Windows product development**, because owner-approved daily-use functionality remains available, the dominant startup cost is a documented first-WebView2 initialization stage, source review found no low-risk Tauri/Wry mechanism that removes that first creation, and these disposable runs did not establish a reproducible active orphan or a security failure. This is a progression recommendation only; it is not Full Technical GO or release readiness. Keep the unchanged startup threshold, the competing-process host check, and session persistence as explicit F6/release gates. No F2 implementation begins until the owner explicitly approves progression.

## F1.2 targeted startup and reliability follow-up

### First-WebView finding and optimization decision

The 5,740 ms first website-view stage (78% of the 7,350 ms four-view startup) is the actionable bottleneck; views 2–4 took 198–287 ms. Pinned-source review confirms that the first Wry child without an injected environment creates the WebView2 environment and waits for completion. That is the first cold browser/runtime start. WebView2 guidance identifies this first creation as a common cold-start cost. Profile creation is included in the same measured Tauri/Wry call, so the available application trace does **not** separate environment creation time from named-profile initialization time.

The existing website views use the same WebView2 user-data-folder root and compatible Wry environment defaults, while Tauri applies distinct named profile identifiers at controller creation. Pinned Tauri 2.13.0 exposes the underlying environment and a builder method to reuse it on Windows; reusing the first compatible website environment for later website views is supported. The shell view uses its own default data-directory arrangement and must not be given the website environment. Reusing an environment for later site views cannot reduce the first-view cost, and those later views are already below 300 ms. Therefore no environment-reuse code change or speculative prewarm was justified by current measurements.

The startup setup callback creates the shell and then website views serially on the Tauri Ready event before returning to normal event-loop dispatch. Wry's environment wait pumps Win32 messages, but this does not prove that shell JavaScript commands are serviceable while setup is blocked. No claim of early shell responsiveness is made. Making the shell interactive first would require a lifecycle sequencing change; that is deferred unless measured user-facing evidence justifies the risk.

Two controlled attempts at a fresh-versus-reused disposable-profile comparison used the same build, four local fixture URLs, config root and profile root per attempt. Fresh-profile windows reached verified four-view readiness in 6,640.7 ms and 6,652.9 ms. The captured latest trace reports native-ready at 6,604 ms, first website view at 5,499 ms, later views at 109/262/133 ms, and all fixture content ready at 6,670 ms; it is published as [fresh disposable startup trace](phase-f1-2-fresh-disposable-startup.csv). Neither attempt produced a close/exit lifecycle trace, so neither can validate a normal shutdown or complete the reused-profile half. At follow-up, the owner reported no visible app/process; independent process queries found the app PID and WebView2 runtime absent, but natural-exit time and exact original process-family attribution were unavailable. This is **INCONCLUSIVE**, not a shutdown pass. A third controlled fixture in the updated release showed the same mismatch: the harness verified readiness and waited for closure, while the owner did not see a Polydeck process/window. The harness session did not return its child-exit classification before it was stopped, so the new fail-fast path is not considered runtime-validated. Disposable roots were removed only after process queries showed no Polydeck or WebView2 runtime processes. No reused-profile run or competing-process runtime test is claimed.

### Instance guard path and lifetime review

The guard is acquired before configuration loading or native view creation and remains a local in `main` through `Builder::run`; RAII releases both Windows named mutexes when the event loop returns or initialization unwinds. The lock key canonicalizes an existing path, or canonicalizes the parent and appends the final filename for a new config file, then normalizes Windows separators and case. The profile root is created before acquisition; the config parent is the application config directory. Thus normal application paths resolve consistently. The new unit regression covers Windows case aliases. These mutexes are owned per process and are not profile data; the guard does not read or alter profile contents.

Automated Windows tests now also prove that independent config/profile pairs can be held concurrently, in addition to rejecting either a duplicate config path or duplicate profile path and releasing locks after drop. A real competing application process and the visible user notice still require host-side runtime validation. No existing instance was disturbed. Initialization failure is protected by the same RAII lifetime in source, but a separate host failure-injection run remains pending.

### Updated verification and gate

- `cargo fmt --all -- --check` — PASS.
- `cargo test --locked --offline` — PASS, **23 tests** (22 application tests, one metrics attribution test; launcher has no tests).
- `cargo build --release --locked --offline --bin polydeck-plus --bin phase_c_metrics` — PASS. Current executable: `target/release/polydeck-plus.exe`; SHA-256 `9D214BCE13AF6D10B75553B4147811D243E34489B58B86B734EC52A6CFBEE6B7`. No production application source or dependency changed in F1.2.
- Current four-second cold-start target — **NOT MET**; the existing 8,619 ms seven-sample median remains authoritative. The 6,640.7 ms partial profile-pair observation is not substituted for that result.
- Fresh/reused profile startup comparison — **PENDING**; two fresh-only traces reached readiness, but neither normal close trace was captured and no reused-profile run completed.
- Competing process notice and failed-init host lock release — **PENDING** host verification. Unit coverage for collision, independent roots, case aliases and RAII release passes.
- Additional natural shutdown timings — **INCONCLUSIVE** for these attempts; the later absence observation has no valid close timestamp. Prior 1,664/1,666 ms observations remain valid.

No startup optimization is supported by current evidence that could plausibly close the approximately 4.6-second gap safely. The first cold WebView2 environment/profile creation cost is the leading explanation, but exact environment-versus-profile breakdown is not measured. The 4-second threshold is unchanged and remains a miss. Recommend that the owner conditionally progress to F2 while keeping startup performance, host duplicate-instance verification and session persistence as mandatory F6/release criteria. This recommendation is not Full Technical GO and does not begin F2.
