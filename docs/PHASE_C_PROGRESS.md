# Polydeck+ Phase C: Technical Spikes

**Status:** Phase C spikes executed; exit assessment is **NO-GO for Phase D pending required evidence**. This is an evidence gap, not a demonstrated Tauri architecture failure.
**Started:** 2026-12-05

**Latest verification session:** 2026-12-05. The rebuilt spike was interactively exercised using fresh screenshot-mapped coordinates after the user dismissed Windows Security. One child close/restore cycle completed, restore recreated the child with its stable shared profile, reorder-to-first changed the visible order, and a half-width window transitioned to the selected single view. A keyboard key reached a focused child input. Fixture runtime probes observed no returned popup window, a rejected geolocation request, and a blocked `file:` navigation. The Windows Security prompt previously followed an AX-index click without a screenshot mapping; that action was not repeated. `cargo fmt -- --check`, `cargo test --locked` (4 passed), `cargo check --locked`, and `cargo build --locked` all passed after the app was closed. Graceful close removed the app window from the native window inventory.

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
| External-origin denial | **PENDING** | The shell's external-navigation probe remained on `https://tauri.localhost`. Real sites still failed DNS resolution (`ERR_NAME_NOT_RESOLVED`), so an untrusted remote child could not be loaded for negative command probes. |
| WebView2 profile directory creation | **PARTIAL** | The Tauri app-data path under `%APPDATA%` failed with `ACCESS_DENIED`; the ignored workspace target directory works. Verify app-local storage in the normal non-sandboxed launch before treating persistence as passed. |

Screenshots were captured in the runtime review conversation, but PNG/JPEG files are not currently stored in the repository. Screenshot artifacts remain **PENDING**. The Windows Security dialog followed the un-mapped accessibility click; the subsequent screenshot-mapped tests proceeded after the user dismissed it.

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
| Popup and permission denial | **PASS, controlled fixture only** | Runtime `window.open` returned no popup window and the CUA inventory showed none; geolocation was rejected without granting permission. Remote-origin behavior remains pending. |
| Add/remove/reorder implementation | **PASS, limited runtime** | A screenshot-mapped close/restore cycle for A completed and reported stable profile reuse; a screenshot-mapped reorder moved A to the first position. No deadlock occurred in this cycle. Repeated cycles remain pending. |
| Repeated create/destroy lifecycle | **PENDING** | One close/restore cycle ran. Repeated cycles and orphan checks remain unverified. Graceful parent-window close completed and the window disappeared from inventory. |
| Responsive resize and DPI | **PASS, limited** | Half-width snap drove the window below the 900 px breakpoint and showed only the selected A view; the 1-column control also updated status. Multi-monitor DPI and repeated resize transitions remain pending. |
| Focus and keyboard input | **PASS, limited** | A key entered the focused fixture input. Cross-view focus, shortcuts, and sustained input remain pending. |
| Popup, permission, and local-resource behavior | **PASS, controlled fixture only** | `window.open` returned no window and the window inventory showed no popup; geolocation rejected with `User denied Geolocation`; `file:` navigation did not replace the fixture. Repeat against an external HTTPS origin remains pending. |

Screenshots of the four-column fixture and profile/ACL results were captured in the review session. They are visible in the task conversation; the current capture path did not export image files into the repository. A fresh screenshot again shows four side-by-side native fixture cards with passing shared/isolated localStorage markers and denied shell-command probes. Export to the repository remains **PENDING**.

## C3 — Compatibility smoke and reduced benchmark

- Bluesky and Reddit navigation were attempted through the shell, but the UI action did not produce a verified remote page. The host previously returned `ERR_NAME_NOT_RESOLVED` for external domains. **Both provider smoke checks remain pending; no compatibility result is inferred.** No credentials were entered.
- A reproducible reduced memory comparison and raw snapshots are in [phase-c-benchmark.md](PHASE_C_BENCHMARK.md) and [phase-c-benchmark.csv](evidence/phase-c-benchmark.csv). It uses the same bundled fixture for Polydeck+ and Edge, with intended Edge tab and positioned-window cases. The tab count and simultaneous window visibility could not be verified; the visible-window row is excluded from conclusions.

The reduced run is a single short process-family snapshot, not a verified process-tree benchmark. The earlier exploratory Edge/browser family run occurred while system memory use was 85%; the latest rerun ran at approximately 76–78%. CPU sampling remains invalid.

## Remaining Phase C checks

- Repeated close/restore/reorder cycles, orphan checks, full resize/DPI/focus/z-order matrix.
- Cookie-based authentication sharing and persistence across restarts; OAuth behavior.
- Redirect, scheme, popup, and new-permission runtime checks against controlled and external HTTPS origins.
- Bluesky and Reddit anonymous smoke tests, then authenticated timeline/list/home-feed product tests only after Phase D authorization.
- Edge comparison for 1 and 2 views, cold/warm startup, reliable process-tree memory, CPU, responsiveness and stability using identical live URLs and equivalent authentication states. Current four-fixture memory snapshots do not satisfy those criteria.
- Two-hour stability test and provisional thresholds (cold start, idle memory, active CPU).
- Product GO is a separate Phase D gate and remains pending, including authenticated Bluesky lists/custom feeds and Reddit home feed.

## Status ledger for Phase C completion

| Area | Status | Current evidence / remaining work |
|---|---|---|
| Locked build and unit checks | **PASS** | `cargo fmt -- --check`, `cargo test --locked` (4/4), `cargo check --locked`, and `cargo build --locked` passed after gracefully closing the app. |
| Native four-view creation and controlled geometry | **PASS, limited** | Four native fixture children were observed together; a single close/restore cycle and reorder-to-first also passed. Repeated lifecycle and broader geometry/DPI tests remain pending. |
| Profile marker sharing/isolation and restart persistence | **PASS, storage only** | The current accessibility tree shows shared A/B and isolated C/D marker tests passing, including marker reuse across app restarts. This does not establish third-party cookie/OAuth behavior. |
| Close/restore/reorder, focus, keyboard, resize/narrow layout, shutdown | **PARTIAL** | One close/restore, reorder-to-first, half-width selected-view layout, keyboard input, and graceful shutdown passed. Repeated lifecycle, orphan detection beyond the immediate process inventory, and full resize/focus tests remain pending. |
| External-origin security negatives and popup/permission behavior | **PARTIAL** | Shell external navigation remained blocked; fixture popup, geolocation and `file:` probes were denied as expected. Remote-origin privilege-denial probes remain pending because DNS resolution failed. |
| Bluesky and Reddit compatibility | **PENDING** | No live remote page was verified in this session; no credentials entered. |
| Edge comparison and stability | **PENDING** | A fresh reduced run recorded Edge process-family snapshots for ordinary tabs (10 processes, 226.5 MiB) and requested positioned windows (30 processes, 656.8 MiB). Polydeck+ recorded zero processes/zero bytes, so its row is invalid. Process ancestry, live Edge tab/window configuration, simultaneous visibility, CPU, responsiveness, repetitions and stability remain unverified. |
| Repository screenshot artifacts | **PENDING** | Screenshots are visible in the review conversation but not yet exported under `docs/evidence/`. |

## Phase C exit assessment

| Technical GO outcome | Assessment |
|---|---|
| Native multi-WebView geometry and lifecycle work reliably | **PARTIAL** — four children render; one close/restore cycle, reorder-to-first, child input, narrow selected-view layout and graceful shutdown passed. Repeated lifecycle and full geometry/focus matrix remain unverified. |
| Shared and isolated browser profiles work correctly | **PARTIAL** — controlled localStorage markers show the intended sharing/isolation. Real browser authentication state has not been tested. |
| Authentication persists across application restarts | **PENDING** — the fixture marker persists; no real login or cookie session was tested. |
| Remote content is isolated from privileged capabilities | **PARTIAL** — shell-only command ACL passed in the controlled fixture, shell navigation was blocked, and popup/permission/local-resource behavior passed on the fixture. External-origin capability probes remain pending. |

**Technical GO: NOT PASSED. Phase D is not authorized.** The evidence supports that the pinned Tauri child-WebView APIs compile and render four controlled views, and a basic lifecycle cycle works. Repeated lifecycle and clean-shutdown validation, real authentication behavior, remote-origin security probes, a valid Polydeck+ benchmark row, and stability evidence are still missing. This is an evidence gap, not demonstrated architectural failure. No fallback trigger has been conclusively met; preserve the approved Tauri → Wry → direct WebView2 → Electron order for any approved continuation.

**Product GO: NOT ASSESSED.** Bluesky and Reddit compatibility and authenticated workflows were not verified. LinkedIn remains optional. The technical and product decision gates remain independent.

No RSS dependencies, social APIs, scraping, external backend, or website-integration code has been introduced. Phase C exit does not authorize Phase D; its GO/NO-GO gate remains closed until the pending technical evidence is reviewed.
