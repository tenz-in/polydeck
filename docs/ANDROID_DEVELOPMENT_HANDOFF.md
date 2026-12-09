# Android Development Handoff

**Status:** G1/G1.1 and the G2 Android foundation are complete. The standalone Kotlin Activity and AndroidX-profiled WebViews are under `android/`; the Windows Tauri application remains separate. See the [G2 implementation and verification report](evidence/g2/G2_ANDROID_FOUNDATION.md).

## Product direction

Keep the personal-use, reading-first, local-first model and sideloadable APK direction. The approved first implementation target is the existing phone/tablet AVD pair; physical devices are later coverage, not a prerequisite for useful progress. Do not assume Windows-specific browser behavior, authentication sharing, filtering, or release gates transfer unchanged.

## G1.1 architecture decision

- Use one native Kotlin Activity with native Android `WebView` instances and a horizontally navigable, width-configurable column container. This supports one focused phone column and multiple tablet columns while keeping the same WebViews alive as the selection changes.
- Use current stable AndroidX WebKit `ProfileStore` profiles and assign each WebView with `WebViewCompat.setProfile` before first use. Check `WebViewFeature.MULTI_PROFILE` at runtime; the API 36 / WebView 133.0.6943.137 tablet probe passed profile sharing, isolation, process-restart persistence, and retained DOM/scroll state.
- Tauri plus AndroidX Activity Embedding remains a viable option for a small fixed number of independent Activities, but it is a poorer fit for arbitrary column widths and one Activity's multi-column state. Do not port the existing Windows child-WebView manager to Android.
- Keep Rust available for small proven platform-independent logic. Add a JNI/shared-library boundary only when a specific feature justifies the extra integration.
- Keep RSS, request filtering, Feed Rewind, and website permissions out of the first Android slice. The D5 transport currently uses `ureq/native-tls` and its resolver is Windows-only; a Rustls swap alone does not make that feed client Android-ready.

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

## Deferred Android work

- Confirm the supported Tauri Android toolchain and target versions at the start of the authorized phase.
- Define phone/tablet workspace navigation and column presentation; the desktop multi-column layout is not assumed to fit a phone viewport.
- Map local data/configuration to Android app-private storage and platform backup behavior.
- Design Android WebView profile/session isolation and lifecycle from documented Android WebView behavior.
- Reimplement native website-view creation, geometry, back navigation, popup/external-link policy, permissions, file/download handling, and lifecycle safeguards using supported Android facilities.
- Reassess filter request interception, filter-list update transport, and cosmetic CSS scope on Android; retain default-off behavior until validated.
- Reassess Feed Rewind with explicit operation limits, isolated execution context, cancellation, and accessible Android controls.
- Add Android-specific dependency, permission, privacy, performance, packaging, signing, and upgrade criteria before implementation.

## G2 completed foundation

1. **Complete:** Native Kotlin project and one-Activity WebView host are in `android/`; the Windows app is unchanged.
2. **Complete:** Phone navigation, tablet multi-column display, adjustable widths, WebView retention, URL/back/reload, and app-private workspace persistence.
3. **Complete:** AndroidX profile creation/selection with runtime feature detection; controlled sharing, isolation and restart persistence verified.
4. **Complete:** Both AVDs launched the fresh APK; orientation and restart checks passed. Screenshots and remaining coverage are in the G2 report.
5. **G3 first iteration complete; Product Owner review pending:** Adaptive native UI is implemented over the G2 browser foundation. Review screenshots and verification notes are in [G3 Android adaptive UI](evidence/g3/G3_ANDROID_ADAPTIVE_UI.md). Do not begin G4 until the Product Owner has reviewed this iteration. Sideloading remains the local distribution path; signing and Play Store are separate decisions.

See [G1 Android Architecture & Feasibility](G1_ANDROID_ARCHITECTURE_FEASIBILITY.md) for the experiment evidence and bounded G2 acceptance checks.
