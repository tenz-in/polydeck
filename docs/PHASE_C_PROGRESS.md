# Polydeck+ Phase C: Technical Spikes

**Status:** Phase C spikes executed; exit assessment is **NO-GO for Phase D pending required evidence**. This is an evidence gap, not a demonstrated Tauri architecture failure.
**Started:** 2026-12-05

**Latest verification session:** 2026-12-05. The built spike was launched and its accessibility tree and screenshot confirmed four native fixture children and live profile/ACL PASS messages. Activating native controls opened a Windows Security PIN prompt, so no UI action was attempted beyond observation. Runtime lifecycle, resize, focus and keyboard checks remain **PENDING**; no PIN was entered. The repository test suite was rerun: `cargo fmt -- --check`, `cargo test --locked` (4 passed), and `cargo check --locked` all passed. Rust emitted only incremental-cache hard-link fallback warnings.

Phase C follows the approved sequence: first prove the local shell and remote-view capability boundary; then add native multi-view geometry and profile/session lifecycle; then run site smoke tests and a reduced Edge comparison. Every result below is scoped to the current spike build. Product GO and all Phase D criteria remain pending.

## C1 — Security boundary harness

### Implemented

- Rust/Tauri 2.13.0 application with Tauri's `unstable` Cargo feature, Wry 0.58.2, `tauri-build` 2.8.0, and `url` 2.5.7. `Cargo.lock` records the resolved graph. The local toolchain is Rust/Cargo 1.99.1 for `x86_64-pc-windows-msvc`.
- One native parent window, one local shell child, and one child with a separate `site-a` label. The child currently loads a bundled ACL test fixture; it does not represent an external website.
- The shell navigation callback accepts only the exact `https://tauri.localhost` origin. Its external-navigation probe attempts `https://example.org/`; the request is cancelled and the local shell stays loaded.
- One explicit capability targets only the `shell` WebView label. `AppManifest` generates permission identifier `allow-shell-probe` for Rust command `shell_probe`; the test fixture's same-origin attempt from `site-a` is rejected by Tauri's ACL.
- Child-view popups and permissions are denied. The fixture and its test-only local-origin exception must be removed before a functional product build.
- WebView2 data is written under ignored `target/phase-c/webview-data` because the host's sandboxed Tauri app-data path returns Windows `ACCESS_DENIED`. This is test-only storage; the approved app-local profile path is still pending validation outside this sandbox.

### C1 evidence

| Check | Result | Evidence / limitation |
|---|---|---|
| Pinned dependency graph and Windows target compile | **PASS** | `cargo check --locked` succeeded with Tauri 2.13.0, Wry 0.58.2, `tauri-build` 2.8.0, and `url` 2.5.7. |
| Native parent window and two child WebViews created | **PASS** | App launched; local shell and fixture are visible in the same native window. |
| Shell-only command available from shell | **PASS** | UI displayed `Local command allowed: shell capability active`. |
| Site-label command denied | **PASS** | Fixture displayed Tauri's denial for `shell_probe`, naming `webview "site-a"` and the only allowed label `shell`. |
| External navigation within privileged shell denied | **PASS** | UI attempted `https://example.org/`; shell remained at `https://tauri.localhost` and displayed the cancellation status. |
| External-origin denial | **PENDING** | The host environment could not resolve `example.com` (`ERR_NAME_NOT_RESOLVED`). C1's capability proof uses a packaged test page with the untrusted child label; repeat against a real HTTPS origin when network access works. |
| WebView2 profile directory creation | **PARTIAL** | The Tauri app-data path under `%APPDATA%` failed with `ACCESS_DENIED`; the ignored workspace target directory works. Verify app-local storage in the normal non-sandboxed launch before treating persistence as passed. |

Screenshots of the shell navigation block and passing child-label ACL probe were captured during the review session. The external website error view was also captured and is retained here as a limitation, not a compatibility pass. The current Phase C session screenshot is visible in the review conversation; exporting screenshot files into `docs/evidence/` remains **PENDING** because activating/capturing the native app is intercepted by Windows Security.

## C2 — Native geometry and profile spike

### Implemented and observed

- One native parent window hosts a privileged local shell plus four native child WebViews, created through Tauri 2.13.0's `unstable` API.
- The shell applies 1/2/4 column bounds, supports selecting A–D, changes to one selected view below 900 logical pixels, and recomputes bounds on resize. Four simultaneous columns and switching between one, two, and four columns were observed in the desktop UI.
- Two stable `profile_identifier` values and a shared data directory are applied: A/B share one profile identifier; C/D share another. A localStorage marker written by the test fixture was visible to its profile mate and invisible to the other pair. The marker remained after an application restart.
- Each fixture reports that attempts to call all four registered shell commands were denied from the site label.
- HTTP(S) destination parsing rejects malformed, credential-bearing, and non-HTTP(S) URLs. The shell's navigation guard accepts only the exact HTTPS `tauri.localhost` origin. The test-only child fixture exception is limited to the exact route and default port.
- The spike now exposes shell-only close, async restore, and reorder-to-first controls for native children. Tauri 2.13.0 documents that `Window::add_child` can deadlock on Windows in synchronous commands or event handlers and recommends async commands or separate threads; `restore_site` is therefore async. [`Window::add_child`](https://docs.rs/tauri/2.13.0/tauri/window/struct.Window.html#method.add_child), [`WebviewBuilder`](https://docs.rs/tauri/2.13.0/tauri/webview/struct.WebviewBuilder.html#method.new), [`Webview::close`](https://docs.rs/tauri/2.13.0/tauri/webview/struct.Webview.html#method.close).

### C2 evidence and limits

| Check | Result | Evidence / limitation |
|---|---|---|
| Four native child views render together | **PASS** | UI screenshot captured; four controlled fixture cards shown in one parent window. |
| 1/2/4 column geometry and selected-view fallback | **PASS, limited** | UI changed among one, two, and four columns. A reproducible resize/DPI matrix was not run. |
| Shared vs isolated profile storage | **PASS, storage only** | Fixture localStorage marker visible in A/B and C/D pairs respectively. This is not proof that third-party authentication cookies or OAuth sessions behave identically. |
| Persistence across app restart | **PASS, storage only** | Same marker was observed after restarting the app. Authentication persistence remains pending. |
| Site labels denied shell commands | **PASS, controlled fixture** | All four fixture pages display denial for every registered command. Repeat against a real external origin remains pending. |
| Popup and permission denial | **CONFIGURED, runtime check pending** | `on_new_window` and `on_permission_request` return deny; an actual external popup/permission prompt was not exercised. |
| Add/remove/reorder implementation | **IMPLEMENTED, runtime pending** | Shell-only async close/restore commands and move-to-first reorder are implemented. Rust tests verify the order mutation; Windows runtime interaction could not be completed because an OS Security PIN dialog blocks CUA activation. No PIN was entered. |
| Repeated create/destroy lifecycle | **PENDING** | Close/restore controls are present, but repeated native cycles have not been observed in the running WebView2 host. |
| Responsive resize and DPI | **PARTIAL** | Resize callback is compiled and four-column geometry is visible; narrow-width/DPI tests were not captured as evidence. |

Screenshots of the four-column fixture and profile/ACL results were captured in the review session. They are visible in the task conversation; the current capture path did not export image files into the repository. A fresh screenshot again shows four side-by-side native fixture cards with passing shared/isolated localStorage markers and denied shell-command probes. Export to the repository remains **PENDING**.

## C3 — Compatibility smoke and reduced benchmark

- Bluesky and Reddit navigation were attempted through the shell, but the UI action did not produce a verified remote page. The host previously returned `ERR_NAME_NOT_RESOLVED` for external domains. **Both provider smoke checks remain pending; no compatibility result is inferred.** No credentials were entered.
- A reproducible reduced memory comparison and raw snapshots are in [phase-c-benchmark.md](PHASE_C_BENCHMARK.md) and [phase-c-benchmark.csv](evidence/phase-c-benchmark.csv). It uses the same bundled fixture for Polydeck+ and Edge, with intended Edge tab and positioned-window cases. The tab count and simultaneous window visibility could not be verified; the visible-window row is excluded from conclusions.

The reduced run is a single short process-family snapshot, not a verified process-tree benchmark. The host's Edge/browser process-family run occurred while system memory use was 85%. CPU sampling was discarded as invalid.

## Remaining Phase C checks

- Runtime close/restore/reorder cycles, repeated view creation/destruction, resize/DPI/focus/z-order matrix.
- Cookie-based authentication sharing and persistence across restarts; OAuth behavior.
- Redirect, scheme, popup, and new-permission runtime checks against controlled and external HTTPS origins.
- Bluesky and Reddit anonymous smoke tests, then authenticated timeline/list/home-feed product tests only after Phase D authorization.
- Edge comparison for 1 and 2 views, cold/warm startup, reliable process-tree memory, CPU, responsiveness and stability using identical live URLs and equivalent authentication states. Current four-fixture memory snapshots do not satisfy those criteria.
- Two-hour stability test and provisional thresholds (cold start, idle memory, active CPU).
- Product GO is a separate Phase D gate and remains pending, including authenticated Bluesky lists/custom feeds and Reddit home feed.

## Status ledger for Phase C completion

| Area | Status | Current evidence / remaining work |
|---|---|---|
| Locked build and unit checks | **PASS** | `cargo fmt -- --check`, `cargo test --locked` (4/4), and `cargo check --locked` rerun in the latest session. |
| Native four-view creation and controlled geometry | **PASS, limited** | Four native fixture children were observed in the running desktop window. The earlier 1/2/4 switching result remains limited to the review-session observation. |
| Profile marker sharing/isolation and restart persistence | **PASS, storage only** | The current accessibility tree shows shared A/B and isolated C/D marker tests passing, including marker reuse across app restarts. This does not establish third-party cookie/OAuth behavior. |
| Close/restore/reorder, focus, keyboard, resize/narrow layout, shutdown | **PENDING** | Controls are present, but the Windows Security PIN overlay prevents UI activation. No lifecycle action or PIN entry was performed. |
| External-origin security negatives and real popup/permission behavior | **PENDING** | Controlled local fixture ACL is positive evidence; actual external HTTPS negative probes and popup/permission attempts are still needed. |
| Bluesky and Reddit compatibility | **PENDING** | No live remote page was verified in this session; no credentials entered. |
| Edge comparison and stability | **PENDING** | Existing measurements are exploratory family snapshots. The window/tab setup and process ancestry are unverified; CPU and stability results are missing. |
| Repository screenshot artifacts | **PENDING** | Screenshots are visible in the review conversation but not yet exported under `docs/evidence/`. |

## Phase C exit assessment

| Technical GO outcome | Assessment |
|---|---|
| Native multi-WebView geometry and lifecycle work reliably | **PARTIAL** — four children render and 1/2/4 geometry controls work; close/restore/reorder are implemented but runtime cycles, stability, and the full resize/focus matrix remain unverified. |
| Shared and isolated browser profiles work correctly | **PARTIAL** — controlled localStorage markers show the intended sharing/isolation. Real browser authentication state has not been tested. |
| Authentication persists across application restarts | **PENDING** — the fixture marker persists; no real login or cookie session was tested. |
| Remote content is isolated from privileged capabilities | **PARTIAL** — shell-only command ACL and external shell navigation block passed locally; untrusted external-origin probes remain pending. |

**Technical GO: NOT PASSED. Phase D is not authorized.** The evidence supports that the pinned Tauri child-WebView APIs compile and render four controlled views, but required lifecycle, authentication, external-origin, performance, and stability evidence is missing. This is still an evidence gap, not demonstrated architectural failure. No fallback trigger has been conclusively met; preserve the approved Tauri → Wry → direct WebView2 → Electron order for any approved continuation.

**Product GO: NOT ASSESSED.** Bluesky and Reddit compatibility and authenticated workflows were not verified. LinkedIn remains optional. The technical and product decision gates remain independent.

No RSS dependencies, social APIs, scraping, external backend, or website-integration code has been introduced. Phase C exit does not authorize Phase D; its GO/NO-GO gate remains closed until the pending technical evidence is reviewed.
