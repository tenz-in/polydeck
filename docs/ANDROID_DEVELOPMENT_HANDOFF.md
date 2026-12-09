# Android Development Handoff

**Status:** Architecture preparation only. Android implementation is not authorized by this document.

## Product direction

Android is a future phase after the Windows product has reached its owner-approved stopping point. Start with Windows-hosted Android emulators, then test on physical phones/tablets. Preserve the personal-use, reading-first, local-first model and sideloadable APK direction. Do not assume Windows-specific browser behavior, authentication sharing, filtering, or release gates transfer unchanged.

## Likely reusable product logic

- `src/workspace.rs`: workspace/column data structures, JSON schema concepts, validation rules, width/order/selection state and migration tests. File paths, atomic replacement details and platform location handling need an Android-appropriate implementation before reuse.
- `src/profile_catalog.rs`: profile identifiers, labels and catalog validation concepts. Android WebView storage/profile isolation differs from WebView2, so profile lifecycle and authentication semantics need Android-specific verification.
- Filter policy and matching behavior in `src/adblock_filter.rs` may offer reusable rules-engine logic. The existing WebView2 request interception and CSS delivery integration is Windows-specific; reuse is conditional on Android WebView interception capabilities and a dedicated security review.
- Bundled static shell/dialog HTML, CSS, icons and design tokens under `web/` may provide a visual starting point. Desktop layout, menus, owned native windows and Tauri command interactions require an Android UI/input design and emulator review.
- Generic URL validation, workspace operations and small pure model helpers can be separated for reuse if Android work is authorized. Keep this as a future extraction decision; no speculative cross-platform abstraction is added in F7.5.

## Windows-specific implementation

- `src/native_views.rs` encapsulates Tauri's unstable child-WebView placement/lifecycle integration and Windows native geometry.
- `src/native_overlay.rs` implements the Win32 column-local Feed Rewind overlay.
- WebView2 DevTools/isolated-world operations used by `src/feed_rewind.rs` depend on `webview2-com` and the WebView2 runtime; Android requires its own WebView execution/cancellation model and security review.
- `src/instance_guard.rs` uses named Windows mutexes for config/profile roots.
- `src/startup_diagnostics.rs`, `src/bin/phase_c_metrics.rs`, and Windows process/working-set measurement are host-specific.
- Windows native menus/dialog ownership, `windows-sys`, Windows COM bindings, NSIS packaging, WebView2 bootstrapper behavior, and the Tauri `unstable` child-view API boundary are not reusable as-is.
- WebView2 profile directories, identifiers, and cleanup semantics are not portable Android browser profiles.

## Android-specific work required

- Confirm the supported Tauri Android toolchain and target versions at the start of the authorized phase.
- Define phone/tablet workspace navigation and column presentation; the desktop multi-column layout is not assumed to fit a phone viewport.
- Map local data/configuration to Android app-private storage and platform backup behavior.
- Design Android WebView profile/session isolation and lifecycle from documented Android WebView behavior.
- Reimplement native website-view creation, geometry, back navigation, popup/external-link policy, permissions, file/download handling, and lifecycle safeguards using supported Android facilities.
- Reassess filter request interception, filter-list update transport, and cosmetic CSS scope on Android; retain default-off behavior until validated.
- Reassess Feed Rewind with explicit operation limits, isolated execution context, cancellation, and accessible Android controls.
- Add Android-specific dependency, permission, privacy, performance, packaging, signing, and upgrade criteria before implementation.

## Suggested handoff sequence

1. Owner approves an Android product scope and emulator-first acceptance plan after Windows review.
2. Build a minimal Tauri Android shell with no authenticated profiles or remote capability expansion.
3. Verify workspace JSON round-trip in app-private storage and a single unprivileged website WebView.
4. Validate local navigation, back handling, lifecycle, theme, responsive phone/tablet UI, and profile separation in emulator.
5. Add approved filtering/Rewind capabilities only after Android-specific security review.
6. Package a sideloadable debug APK for owner review; move to signed distribution only under a separate release decision.

No Android code, dependency, build configuration, browser profile, or platform abstraction was changed for this handoff.
