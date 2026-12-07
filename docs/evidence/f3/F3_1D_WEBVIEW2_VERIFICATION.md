# F3.1D — WebView2 Semantic Anchor Verification

**Baseline:** `75a0d52`

**Status:** Synthetic WebView2 core scenario **PASS**; live-site feasibility is not authorized by this report.

**Scope:** Standalone spike only. No production Polydeck code, dependencies, capabilities, accounts, or profiles were changed.

## Owner-run F3.1C evidence

The owner ran the F3.1C harness with Microsoft Edge (`msedge.exe`; version was not captured) on a local synthetic feed. The sanitized [scenario record](F3_1C_OWNER_CHROMIUM_RESULTS.json) contains 11 expected outcomes: same anchor `item-040` after seven new items were inserted above it, `item-041` as the next older item, zero viewport-height geometry error, successful reordered/nested/delayed/incremental cases, safe absent/ambiguous/stale failures, wheel cancellation, and six rejected malformed host records. The result verifies the owner’s Chromium run; it is not WebView2-specific evidence or live-site acceptance.

The historical F3.1C Edge and Chrome agent-environment launch failures remain valid observations from that environment and are superseded only for the Chromium synthetic scenario outcome. The raw owner result remains under ignored `target/f3_1c/`; the committed copy omits absolute paths and credentials. The two original disposable profile directories were retained. Process-family inspection was denied by the execution environment, so process cleanup and profile deletion remain **PENDING**; nothing was deleted and no process was terminated.

## Standalone WebView2 experiment

The implementation is isolated in [`spikes/f3_1d/wv2-host`](../../../spikes/f3_1d/wv2-host). It uses pinned Tauri `2.13.0`/Wry `0.58.2`, `webview2-com 0.39.1`, and `windows 0.62.2` APIs. Tauri's `unstable` feature is enabled only in this standalone spike to use `with_webview` and obtain the native `ICoreWebView2`. `windows 0.62.2` matches the WebView2 binding's Windows type version; the production application's dependency graph is unchanged. The separate lockfile is committed.

The app loads only a bundled synthetic fixture under the local `https://tauri.localhost` asset route. Navigation is allow-listed to the two fixture URLs; CSP disallows network connections, images, objects, forms and frames. There is no custom IPC command handler, plugin, or configured Tauri capability. A PID-specific WebView2 data directory and result files are created only under ignored `target/f3_1d/`. DevTools UI is disabled; there is no listening remote-debugging port. Host code calls WebView2's `ICoreWebView2.CallDevToolsProtocolMethod` directly.

### Runtime result

The release binary `target/f3_1d_wv2/release/polydeck-f3-1d-webview2-probe.exe` was built and executed twice in the Windows environment; both runs recorded the same core result. The [sanitized result](F3_1D_WEBVIEW2_RESULTS.json) records:

| Check | Result |
|---|---|
| Capture semantic anchor in isolated world | **PASS** — synthetic permalink for `item-040`, finite viewport ratio validated by Rust. |
| Persist between fixture document sessions | **PASS** — minimal synthetic JSON record written below ignored `target/f3_1d/`. |
| Recreate document and invalidate prior generation | **PASS** — new CDP loader ID observed after navigation. |
| Insert seven items above saved anchor and restore same item | **PASS** — `item-040` restored. |
| Geometric alignment | **PASS** — measured error `0` viewport heights (requested ratio about `0.29982`). |
| Continue to older content | **PASS** — `item-041` was visible after the continuation action. |
| Isolated JavaScript globals | **PASS** — page marker was not visible from the probe world and probe marker was not visible from page main world. |
| Shared DOM | **PASS** — the isolated context observed the page-created prepended node. This remains hostile, page-controlled data. |
| Host record validation | **PASS** — Rust checks exact fields, version, HTTPS fixture key syntax, length and finite ratio before reuse. |
| Privileged shell API | **PASS, scoped** — no application commands are registered and Tauri capabilities are empty. The Tauri internal transport symbol exists in the document; its mere presence is not treated as a privilege. No remote website was loaded and this does not prove isolation for a production remote WebView. |
| Native WebView controller destruction/recreation | **PENDING** — this probe navigates the existing WebView2 controller to a new document. It verifies document-session restoration and loader invalidation, not destruction and recreation of the controller itself. |
| Cancellation via physical user input; failure matrix | **PENDING** — the owner Chromium harness covers synthetic wheel cancellation and safe failure cases. Those results are not duplicated as WebView2 physical-input tests. |
| Runtime version, process-family attribution and disposable profile cleanup | **PENDING** — runtime version and process creation-time/parent-family evidence were not captured. PID-specific profiles are retained. |
| Screenshot | **PENDING** — no screenshot was captured; JSON assertions are the reproducible evidence. |

The probe completed normally and wrote `status: PASS`. A non-fatal Chromium diagnostic (`Failed to unregister class Chrome_WidgetWin_0`, error 1412) was emitted during shutdown; the process returned code 0 and the scenario record was complete. It recorded that its own WebView2 profile was retained. `Get-Process` showed no probe executable or `msedgewebview2` process at the post-run check, but parent/creation-time attribution was unavailable, so the process-family cleanup criterion is **PENDING**, not passed. Both WebView2 probe profiles and the two owner F3.1C profiles remain in ignored `target/` pending a verifiable process-family check.

The native run initially failed a broader assertion because the Tauri transport symbol was present. The check was corrected to separate JavaScript world isolation from actual registered capabilities; the successful run confirms zero configured capabilities and zero application command handlers. This is not evidence that arbitrary Tauri applications expose no transport.

## Chromium CDP versus WebView2 host-side CDP

| Aspect | Standalone Edge/Chromium runner | WebView2 experiment |
|---|---|---|
| Access path | Loopback TCP DevTools endpoint and browser target/session | In-process host call to `ICoreWebView2.CallDevToolsProtocolMethod` |
| Execution | CDP messages sent over the debugging socket | CDP method and JSON parameters sent through the WebView2 COM API; completion returned through a COM callback |
| `Page.createIsolatedWorld` and `Runtime.evaluate` | Owner-run Edge evidence reports both succeeded in that Chromium build | Both methods succeeded against the installed WebView2 runtime in the standalone Tauri host |
| Isolation scope | Standalone browser page has no Tauri host bridge | Probe document is a bundled Tauri asset; static configuration has no commands/capabilities. This does not test an external-origin Polydeck view. |
| Coverage boundary | Chromium engine result | WebView2 API transport and synthetic local document result; not proof of identical behavior across runtime versions or arbitrary sites |

Shared protocol method names do not establish identical target discovery, frame lifecycle, permission, versioning, or application-security behavior. In particular, this test does not expose remote debugging in production and does not justify evaluating scripts in third-party sites.

## Security assessment

- Synthetic local content only; no Bluesky, Reddit, authentication, or user profile data.
- The host, not page JavaScript, validates all persisted anchor fields. Page-provided DOM identifiers are untrusted even across isolated worlds because the DOM is shared.
- Each operation obtains the current main-frame ID and loader ID and checks the expected bundled fixture URL. The saved loader ID is compared after navigation; stale-generation evidence from owner Chromium remains separately labeled.
- The test calls only read/position fixture logic. There is no external-page bridge or registered privileged command.
- No remote debugging port, security setting change, browser identity change, or website injection occurred.
- The browser profile is disposable and isolated under `target/f3_1d`; retained data has not been inspected or removed.

The experiment is evidence for an isolated-world mechanism, not authorization to deploy semantic probes to external sites. A production design would still need explicit navigation/context-generation gates, bounded execution and host validation, and must stop when a site lacks a stable permitted identifier.

## Build and test evidence

- `cargo check --offline --manifest-path spikes/f3_1d/wv2-host/Cargo.toml --target-dir target/f3_1d_wv2`: **PASS**.
- `cargo run --offline --release ...` (command below): **PASS twice**, exit code 0 and complete core JSON result.
- `cargo test --offline --manifest-path spikes/f3_1d/wv2-host/Cargo.toml --target-dir target/f3_1d_wv2`: **PASS, 0 tests defined**; this is compile/test-harness validation, not scenario coverage.
- `cargo fmt --check` and `git diff --check`: **PASS** after formatting.
- F3.1C Node syntax checks and `node spikes/f3_1c/runner.mjs --validate-only`: **PASS**; one valid record accepted and six malformed records rejected.

## Reproduction

From a normal Windows checkout with the pinned crates cached and the WebView2 Runtime available:

```powershell
cargo run --offline --release --manifest-path .\spikes\f3_1d\wv2-host\Cargo.toml --target-dir .\target\f3_1d_wv2
```

The executable creates a unique `target\f3_1d\webview2-profile-<pid>` directory. On successful completion it exits with code 0 and writes `target\f3_1d\webview2-results.json`; on a failed assertion it writes a failure record and exits nonzero. Do not remove retained profile directories until their WebView2 process family has been verified exited.

## Proposed next review scope: restricted live-site feasibility

**Recommendation: CONDITIONAL GO for owner review of a separate, narrowly scoped feasibility experiment; live-site testing is not authorized here.** If approved later, use an explicitly owner-selected Bluesky and Reddit session on the normal host and do not collect or persist credentials, tokens, cookies, post text, author names, or screenshots of personal feeds. Test only whether a bounded, read-only anchor candidate exists for the currently visible item and whether restore can be safely canceled; avoid extraction, automated scrolling, DOM enumeration beyond the bounded probe, and all actions that modify an account.

The proposal must first review, per platform and feed type: stable post identifiers/permalinks; actual DOM structure and accessibility semantics; virtualized lists; incremental loading; chronological versus ranked ordering; route/context changes and in-feed context; safe absence/ambiguity outcomes; operation, time and traversal limits; user cancellation; site terms and provider restrictions; privacy/storage boundaries; and compatibility drift/maintenance cost. Main feed, lists/custom feeds, Reddit home and communities are distinct structures and must not be assumed equivalent. The test should stop if a stable permitted key cannot be established without scraping, security bypass, spoofing or injecting into the production app's remote pages. No account writing actions are in scope.

## F3.1D decision

**WebView2 synthetic mechanism: PASS for the core same-semantic-item document-session scenario.**

**Restricted live-site feasibility: CONDITIONAL GO recommendation only; requires the next explicit review and authorization.**

**F3.2 production implementation: NOT AUTHORIZED.**
Full Technical GO and Product GO remain outstanding.
