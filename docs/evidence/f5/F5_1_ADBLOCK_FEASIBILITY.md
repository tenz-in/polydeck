# F5.1 — Ad and Tracker Blocking Feasibility

**Baseline:** `632acdf`  
**Status:** F5.1 isolated feasibility spike complete; production integration is not authorized.  
**Recommendation:** **CONDITIONAL GO** to review a compact F5.2 production design. Do not integrate the spike into Polydeck until that design, filter-list licensing/update policy and runtime gates are approved.

## Executive result

A bounded Windows prototype intercepted requests from three native WebView2 child views and passed each request through the same `Arc<adblock::Engine>`. A synthetic ad request and tracker request were blocked in the enabled view; both were delivered when blocking was disabled and when the local-site exception was enabled; a legitimate image and stylesheet remained available in the enabled view. The app used a local loopback fixture, a unique run query to avoid cached responses, no user profile, no remote network, no IPC commands and no website content injection.

This demonstrates that the pinned Tauri/Wry/WebView2 stack can host a shared request matcher at the native WebView2 request boundary. It does **not** establish compatibility with real websites or filter lists, production latency/memory, list update integrity, full shutdown of the WebView2 process family, cosmetic filtering, or Product GO.

## F4 closeout carried with this package

The owner reports successful functional testing of the extended multi-column review build, except Alt/Ctrl+wheel horizontal navigation. Record that as a positive **owner functional review**, not a pass for the remaining eight-view technical matrix. The requested product decision defers modifier-wheel navigation to backlog; revisit native routing in F6 only if relevant. This is not a technical waiver.

Eight-view resource, lifecycle, persistence, DPI, and remaining functional evidence stays pending. Ordinary product mode remains capped at four columns until the applicable capacity gates pass. F4 technical acceptance is **CONDITIONAL / OPEN**.

No additional F4 eight-view resource samples were produced in this package: the only executed native runtime here was the isolated three-view filter fixture, which is not a valid substitute for the F4 review workspace. The four/eight-view memory and CPU matrix remains pending and must be measured in its own controlled review run.

## Findings and implementation boundary

### WebView2 interception

Microsoft documents `WebResourceRequested` as a host API to inspect requests and provide a response, including blocking page resources. A URL/resource-context filter is registered before navigating the child view; the event then evaluates requests and sets a local `204 No Content` response for blocked synthetic requests. The prototype subscribes to image, stylesheet, script, media, font, XHR and other request contexts using `COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL`, so production work must explicitly scope and test which contexts are actually matched.

The matching handler is synchronous and runs on the WebView2/UI event path. The measured interval is only the matcher call; it excludes COM property access, request callback scheduling and overall browser/render delay. A slow rule engine or large ruleset could affect rendering. Keep work bounded, prebuild the engine/rules before navigation, and measure real workloads before release. Avoid blocking I/O, filter updates or disk access in this callback.

Tauri 2.13.0 exposes the child WebView construction path behind its `unstable` feature; the spike uses `Webview::with_webview` to access the pinned Windows platform controller and install the WebView2 COM event. That Tauri API surface remains an upgrade/maintenance risk. The compatibility code is isolated in `spikes/f5_1`; the production application manifest, lockfile, command set and capabilities are unchanged.

Official WebView2 documentation warns that request interception is lower-level and more complex than common WebView APIs, and documents filters and custom responses. The API does not make the host's filter-list supply chain safe by itself. See [WebResourceRequested guidance](https://learn.microsoft.com/en-us/microsoft-edge/webview2/how-to/webresourcerequested), [WebView2 request filtering](https://learn.microsoft.com/en-us/dotnet/api/microsoft.web.webview2.core.corewebview2.addwebresourcerequestedfilter?view=webview2-dotnet-1.0.664.37), and [Tauri 2.13.0 Webview API](https://docs.rs/tauri/2.13.0/tauri/webview/struct.Webview.html).

### Filtering engine and lists

| Candidate | Findings | Decision |
|---|---|---|
| `adblock` / adblock-rust `=0.13.6` | Current package inspected on 2026-12-08; supports Adblock Plus filter syntax and network matching; crate metadata reports MPL-2.0, edition 2024, unknown MSRV. It was published 2026-11-17 and compiled with the repository toolchain (`rustc 1.99.1`). The spike disables the default `single-thread` feature and enables `embedded-domain-resolver` and `full-regex-handling`; this permits the engine to be shared in an `Arc`. Default `content-blocking`, CSS validation and selector features are not enabled. | Best-fit candidate for F5.2 request-level matching. Pin and review license notices on integration. Recheck maintenance, MSRV and advisories before any dependency adoption. |
| EasyList / EasyPrivacy | Candidate ABP-format lists; neither was downloaded or used. The EasyList repository is dual-licensed GPL-3.0-or-later or CC-BY-SA-3.0-or-later, with attribution and share-alike terms. Externally hosted subscriptions may have separate terms. | Do not bundle/update lists until exact list provenance, license obligations, redistribution and update integrity have been reviewed. |
| Handwritten rules | Minimal and easy to audit, but not a practical coverage strategy for common ad/tracker endpoints. | Appropriate only for synthetic fixtures or narrow application-owned exceptions. |
| Cosmetic selectors / script or CSS injection | Would modify rendered site content, exceed this request-blocking experiment, and create fragile platform-specific behavior. | Excluded. No cosmetic filtering or content injection. |

The isolated spike directly pins `adblock = 0.13.6`, `tauri = 2.13.0` with `unstable`, `tauri-build = 2.8.0`, `webview2-com = 0.39.1`, `windows = 0.62.2`, and `url = 2.5.9`. `windows` enables only `Win32_System_Com` directly. The generated spike lockfile resolves 415 packages across target/build dependencies; the existing production lockfile remains unchanged. A normal-target `cargo tree` for the spike showed 294 unique package/version rows. Those are different counts and should not be read as a package delta. The adblock feature tree contains `addr`, `embedded-domain-resolver` and `full-regex-handling`; it does not enable cosmetic selectors or CSS validation.

`adblock-rust` is MPL-2.0; retain required notices and comply with MPL source availability if the library itself is modified. `tauri` and `tauri-build` report MIT/Apache-2.0, `webview2-com` MIT, `windows` MIT/Apache-2.0, and `url` MIT/Apache-2.0. `cargo audit --file spikes/f5_1/Cargo.lock --no-fetch` scanned 415 locked packages against the locally installed advisory database: no vulnerability advisory was reported, and one informational unmaintained warning was reported for `chrono 0.4.45` (`RUSTSEC-2026-0543`, no fixed release). It is present in the lock graph but did not appear in the normal-target inverted tree query. A fresh advisory DB update was not available because the local advisory database lock was read-only; fresh audit is **PENDING**. See [adblock crate metadata](https://docs.rs/crate/adblock/0.13.6), [adblock-rust source](https://github.com/brave/adblock-rust), [EasyList license](https://easylist.to/pages/licence.html), and [RustSec chrono advisory](https://rustsec.org/advisories/RUSTSEC-2026-0543.html).

## Prototype architecture

This is a Windows-only hook proof. The filtering decision depends on ABP-compatible Rust rules rather than a WebView-specific feature; Android would require a separate adapter against Android System WebView request interception and lifecycle behavior. Reuse of the engine on Android is plausible but unverified; Android remains out of scope.

- A standalone Tauri window owns three side-by-side native child WebViews: `blocking`, `disabled`, and `exception`.
- A local fixture server binds only to `127.0.0.1` on an OS-assigned ephemeral port. The only allowed navigation is the matching loopback origin and `/f5/` path (or initial `about:blank`). Remote navigation is rejected.
- Each child starts at `about:blank`; its WebView2 request filter and event handler are attached before navigating to the fixture. This avoids the initial-request race.
- A single `Arc<Engine>` is cloned to each event callback. The prototype rules block only the synthetic `/ads/ad.png` and `/track/pixel.png` requests for the blocking case. The disabled case bypasses matching; the exception case skips matching for the fixture site's origin.
- Blocked requests receive an empty local 204 response. Allowed requests proceed to the fixture server. A per-run cache-busting query and per-case server request counters establish that each policy made fresh requests instead of displaying cached assets.
- There are no registered Tauri commands or capabilities. The shell CSP is restrictive, DevTools are off, and page content has no privileged host bridge. No production config, website profile or dependency graph is changed.
- Metrics contain only counts and elapsed time; the spike does not persist request URLs or page text. A close record is written to `target/f5_1/f5_1_runtime_results.json` (ignored by Git).

## Runtime evidence and measurements

The current Windows 11 runtime was visually inspected and closed normally. The application window disappeared and the spike executable was no longer listed as a running application. No unrelated Edge/WebView2 process was terminated. The [privacy-safe screenshot](F5_1_SYNTHETIC_RUNTIME.jpg) shows only the three synthetic policies. The exact close observation does not attribute or prove termination of every WebView2 child process.

Runtime result from the current cache-busted run:

| Measure | Result |
|---|---:|
| Native child WebViews | 3 |
| Shared engine | `true` (`Arc::ptr_eq`) |
| Blocked requests | 2 |
| Allowed requests | 14 |
| Site-exception bypass hits | 4 |
| Blocking case fixture counts | document 1, stylesheet 1, legitimate image 1; no ad/tracker request reached server |
| Disabled case fixture counts | document 1, legitimate image 1, ad 1, tracker 1 |
| Exception case fixture counts | document 1, stylesheet 1, legitimate image 1, ad 1, tracker 1 |
| Matcher time | 1,544,800 ns total across handled requests; maximum single measured matcher call 1,086,400 ns |
| External network | none |
| Spike executable | exited after normal window close; no force termination |

The 1.0864 ms maximum is a small synthetic sample, not a percentile, sustained throughput result, or end-to-end request latency. The first call may include cold matcher work. Memory, CPU under representative concurrent browsing, browser-process-family cleanup, filter-list parse/build time and real-site compatibility were not measured. The sanitized count/timing record is in [F5.1 runtime metrics](F5_1_RUNTIME_METRICS.json); the ignored raw run file remains under `target` locally.

## Product behavior proposal for F5.2

- Blocking stays optional and **off by default**. Provide a global preference and a per-column enable/disable override through the existing native menu; do not add a permanent toolbar control.
- Provide a clear “Allow this site” exception and an immediate per-column “Pause blocking” recovery path. Exceptions should be explicit and origin-scoped; never silently broaden an exception to an unrelated host.
- Show a compact enabled/paused indicator and a local count for the current view. Do not store browsing histories, request URLs or content; do not send telemetry.
- Filter matching necessarily sees request URL, source URL, method and resource type in memory. Do not log or persist those values. Credentials, cookies and headers are not read by this design.
- Use locally bundled, versioned list snapshots only after license/provenance review. Any online update design must validate source, TLS, size, format, list license and cryptographic integrity before an atomic local replacement; it must have a last-known-good rollback and explicit recovery if lists fail parsing. No updater exists in this spike.
- Network-level request blocking only. No CSS rules, cosmetic removal, injected JavaScript, user-agent changes, auth/paywall bypass, or external website IPC privileges.

## Security and privacy assessment

The prototype is isolated from ordinary Polydeck profiles and content. The loopback-only fixture and navigation guard prevent it from reaching Bluesky, Reddit or arbitrary sites. No authenticated profiles are opened, inspected, copied or deleted. The generated config has no capabilities, and there are no Tauri IPC commands for remote content to invoke.

For production, the callback is privileged native code receiving WebView2 request metadata. Keep this boundary narrow: rule evaluation only, fixed safe 204 cancellation response, no command dispatch, no content/body reading, no cookie/header access, no arbitrary response construction from filter text, and no logging of request identifiers. Treat filter lists as untrusted input and bound their size, parsing, compilation time and rule count. Engine/list replacement should occur off the callback path, then swap a validated immutable engine safely.

Microsoft notes that `WebResourceRequested` can modify requests and that cookies/auth headers may be present in the WebView2 networking sequence. This prototype does not access those data. [WebView2 request interception guidance](https://learn.microsoft.com/en-us/microsoft-edge/webview2/how-to/webresourcerequested) and its [threading model](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/threading-model) support keeping event callbacks short; they do not endorse arbitrary synchronous heavy work.

## F5.2 proposed architecture

1. Add a Windows-only adapter behind the existing `native_views.rs` compatibility boundary; register the COM filter before each external view navigates. Do not add commands/capabilities for website views.
2. Own one immutable `Arc<Engine>` per configuration/list generation and share it among active native website views. Apply global and per-column settings plus origin exceptions in Rust-owned state.
3. In the request event, derive only the fields needed for ABP matching and resource context; apply a validated local decision; return quickly. Do not perform I/O or list updates on the UI callback.
4. Keep list files and settings in application-local data, separate from WebView2 profile directories. Never place credentials, cookies, session data or browsing history in configuration.
5. Implement a safe default-off setting, scoped exception, immediate pause/allow recovery, concise local status, diagnostics limited to aggregate counts/timing, and migration tests.
6. Before enabling by default or shipping lists, complete provenance/license review, signed or otherwise integrity-verified update design, dependency/advisory audit, compatibility testing and performance benchmarks. The owner must separately approve F5.2 implementation.

## Acceptance matrix

| Check | Result | Evidence / limit |
|---|---|---|
| Pinned stack builds on Windows | **PASS** | `cargo check`/release build completed for isolated spike; Rust toolchain 1.99.1. |
| Synthetic known ad blocked | **PASS** | Blocking page reports blocked; server received zero blocking-case ad requests. |
| Synthetic tracker blocked | **PASS** | Blocking page reports blocked; server received zero blocking-case tracker requests. |
| Legitimate resources allowed | **PASS** | Blocking case server received stylesheet and image; page reports legitimate image loaded. |
| Enable/disable | **PASS** | Disabled case fetched both synthetic resources; no blocking decisions for that policy. |
| Site exception | **PASS** | Exception case fetched both synthetic resources and recorded 4 bypass hits. |
| Shared engine across multiple WebViews | **PASS — bounded** | Same `Arc` identity is used by three simultaneously instantiated views. No stress/concurrency benchmark. |
| Network isolation | **PASS — prototype scope** | Only loopback fixture traffic; no remote network. |
| Matcher overhead | **PASS — exploratory sample** | 16 intercepted decisions, 1.5448 ms sum, 1.0864 ms max; excludes callback/composition overhead and is not a product performance gate. |
| Normal app-window close | **PASS — one run** | Closed normally; spike app/window disappeared. |
| Full WebView2 process-family cleanup | **PENDING** | Descendant/utility process attribution and natural exit timing were not established. |
| EasyList/EasyPrivacy load, coverage and legal distribution | **PENDING** | No real list downloaded or loaded. License/provenance review remains. |
| Real-site compatibility, false positives and recovery UX | **PENDING** | No external site tested. |
| Fresh advisory database audit | **PENDING** | Existing local DB scan found no vuln advisories and one `chrono` unmaintained info advisory; DB refresh blocked by read-only lock. |
| Memory/CPU and sustained request load | **PENDING** | No representative workload measurement. |
| Production integration or security regression | **NOT RUN / NOT AUTHORIZED** | Production dependency graph and capability configuration were not changed. |

## Regression and build evidence

- Spike tests: 3/3 pass (`cargo test --manifest-path spikes/f5_1/Cargo.toml --offline`).
- Existing command/capability/UI regression tests: 12/12 pass (`node --test tests/web/command-capabilities.test.cjs tests/web/native-ui-exclusive.test.cjs`).
- Production Rust regression suite: 42 tests pass across the app and metrics utility; launcher target has no unit tests.
- Rust formatting check: `cargo fmt --check` passes for the spike; production formatting and final diff whitespace checks are run before commit.
- Production `Cargo.toml`, `Cargo.lock`, command manifest and capabilities remain unchanged.
- Spike build output: `target/f5_1_spike_build/release/polydeck-f5-1-request-filter-spike.exe`.
- Run it from repository root with: `& .\target\f5_1_spike_build\release\polydeck-f5-1-request-filter-spike.exe`.
- It uses only synthetic local requests and writes aggregate results to `target/f5_1/f5_1_runtime_results.json` when the window closes normally.

## Recommendation

**CONDITIONAL GO** to an owner review of F5.2 production design and scope. The native interception seam and a shared Rust matcher are technically demonstrated on the pinned Windows stack. Production integration must remain blocked until list licensing/provenance and update integrity, callback latency and memory, WebView2 process lifecycle, false-positive recovery, and real-site compatibility are addressed. No external-site testing, list downloads, production dependency changes, or F5.2 code are included here.
