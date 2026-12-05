# Polydeck+ Phase C: Technical Spikes

**Status:** Phase C spikes executed; exit assessment is **NO-GO for Phase D pending required evidence**. This is an evidence gap, not a demonstrated Tauri architecture failure.
**Started:** 2026-12-05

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

Screenshots of the shell navigation block and passing child-label ACL probe were captured during the review session. The external website error view was also captured and is retained here as a limitation, not a compatibility pass.

## C2 — Native geometry and profile spike

### Implemented and observed

- One native parent window hosts a privileged local shell plus four native child WebViews, created through Tauri 2.13.0's `unstable` API.
- The shell applies 1/2/4 column bounds, supports selecting A–D, changes to one selected view below 900 logical pixels, and recomputes bounds on resize. Four simultaneous columns and switching between one, two, and four columns were observed in the desktop UI.
- Two stable `profile_identifier` values and a shared data directory are applied: A/B share one profile identifier; C/D share another. A localStorage marker written by the test fixture was visible to its profile mate and invisible to the other pair. The marker remained after an application restart.
- Each fixture reports that attempts to call all four registered shell commands were denied from the site label.
- HTTP(S) destination parsing rejects malformed, credential-bearing, and non-HTTP(S) URLs. The shell's navigation guard accepts only the exact HTTPS `tauri.localhost` origin. The test-only child fixture exception is limited to the exact route and default port.

### C2 evidence and limits

| Check | Result | Evidence / limitation |
|---|---|---|
| Four native child views render together | **PASS** | UI screenshot captured; four controlled fixture cards shown in one parent window. |
| 1/2/4 column geometry and selected-view fallback | **PASS, limited** | UI changed among one, two, and four columns. A reproducible resize/DPI matrix was not run. |
| Shared vs isolated profile storage | **PASS, storage only** | Fixture localStorage marker visible in A/B and C/D pairs respectively. This is not proof that third-party authentication cookies or OAuth sessions behave identically. |
| Persistence across app restart | **PASS, storage only** | Same marker was observed after restarting the app. Authentication persistence remains pending. |
| Site labels denied shell commands | **PASS, controlled fixture** | All four fixture pages display denial for every registered command. Repeat against a real external origin remains pending. |
| Popup and permission denial | **CONFIGURED, runtime check pending** | `on_new_window` and `on_permission_request` return deny; an actual external popup/permission prompt was not exercised. |
| Add/remove/reorder and repeated lifecycle | **PENDING** | The spike creates four children during setup and hides/shows them; it does not yet destroy/recreate or reorder child views. |
| Responsive resize and DPI | **PARTIAL** | Resize callback is compiled and four-column geometry is visible; narrow-width/DPI tests were not captured as evidence. |

Screenshots of the four-column fixture and profile/ACL results were captured in the review session. They are visible in the task conversation; the current capture path did not export image files into the repository.

## Pending Phase C checks

- Add/remove/reorder lifecycle, repeated view creation/destruction, resize/DPI/focus/z-order matrix.
- Cookie-based authentication sharing and persistence across restarts; OAuth behavior.
- Redirect, scheme, popup, and new-permission runtime checks against controlled and external HTTPS origins.
- Bluesky and Reddit anonymous smoke tests, then authenticated timeline/list/home-feed product tests only after Phase D authorization.
- Edge comparison for 1 and 2 views, cold/warm startup, reliable process-tree memory, CPU, responsiveness and stability using identical live URLs and equivalent authentication states. Current four-fixture memory snapshots do not satisfy those criteria.
- Two-hour stability test and provisional thresholds (cold start, idle memory, active CPU).
- Product GO is a separate Phase D gate and remains pending, including authenticated Bluesky lists/custom feeds and Reddit home feed.

No RSS dependencies, social APIs, scraping, external backend, or website-integration code has been introduced. Phase C exit does not authorize Phase D; its GO/NO-GO gate remains closed until the pending technical evidence is reviewed.
