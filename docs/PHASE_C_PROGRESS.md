# Polydeck+ Phase C: Technical Spikes

**Status:** In progress; C1 security-boundary harness complete. Technical GO/NO-GO not yet assessed.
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

## Pending Phase C checks

- Four simultaneous native site views, resize/DPI/focus/z-order/add/remove/reorder lifecycle.
- Shared and isolated `profile_identifier` behavior and persistence across process restarts.
- Redirect, scheme, popup, and new-permission behavior against controlled and external HTTPS origins.
- Bluesky and Reddit anonymous compatibility smoke tests. Authentication workflows are not assessed; no credentials or site interactions have been entered.
- Reduced reproducible benchmark against Edge ordinary tabs and simultaneously visible Edge windows, at 1, 2, and 4 views. No performance numbers have been collected yet.
- Two-hour stability test and all provisional technical thresholds.
- Product GO is a separate Phase D gate and remains pending, including authenticated Bluesky lists/custom feeds and Reddit home feed.

No RSS dependencies, social APIs, scraping, external backend, or website-integration code has been introduced.
