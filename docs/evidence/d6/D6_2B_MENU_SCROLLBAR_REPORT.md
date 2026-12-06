# D6.2B — Menu Stacking Fix and Scrollbar Feasibility

**Starting commit:** `c41c5e7e7e919874b45a101e2855be9a443c465e`
**Status:** Implementation and automated validation complete; native popup interaction remains pending normal-host confirmation.
**Review gate:** D6.2B. The full D6 performance benchmark has not started.

## Owner-verified results retained

The owner confirms these earlier behaviors pass and are approved:

- Blue visual palette: **PASS — owner approved**.
- User-initiated external links open in the Windows default browser: **PASS — owner verified**.
- Divider dragging changes individual widths in both directions: **PASS — owner verified**.
- Unequal column widths persist: **PASS — owner verified**.

The resizing interaction is retained without redesign. No personal-feed screenshots are included.

## Native menu stacking diagnosis

**Cause confirmed in source:** `apply_layout()` bounds the privileged shell WebView to the compact application chrome (normally 68 logical pixels). Website content is rendered by separate native sibling WebViews positioned below it. Several shell menus were ordinary DOM descendants positioned outside the shell WebView's native rectangle. CSS `z-index` only orders elements inside that shell surface; it cannot raise those descendants above another native WebView surface. The `panel_open` field and command were present, but the native layout path never enlarged the shell, so the panel's CSS state could not solve native clipping or occlusion.

**Correction implemented:** workspace selection and management, narrow-mode column selection, Add Column, column overflow/profile controls, and settings now open compact owned native popup windows. Their position is anchored from the shell control's logical client coordinates, converted using the window scale factor, then flipped above the control or clamped to the current monitor work area. The popup is owned by the main window and is not globally topmost. It does not add a permanent bar or change website WebView geometry.

Popup focus loss closes it; Escape and the close control use a local action route; shell-side handling restores focus to the triggering control. Selection and form controls retain a visible focus ring and native keyboard behavior. The native runtime placement, focus ordering, outside-click behavior, Windows display scaling and multiple-monitor edge cases are **PENDING** until checked on the ordinary Windows host.

### Privilege boundary

- The existing `workspace-shell` capability is still assigned only to the `shell` WebView label.
- Popup WebViews use distinct labels, receive no shell command capability, deny new windows and permissions, and accept navigation only to their exact bundled `shell-popup.html` document or a strict allowlist of local action routes.
- Popup data is initialized only into that bundled local document; form values are revalidated by Rust commands. Unknown routes, schemes, fields, duplicate fields and disallowed profile/action values are rejected.
- Website WebViews do not gain a path to invoke shell commands. No external website JavaScript or CSS is injected.
- Automated route tests cover exact document origin/path, HTTPS-only actions, unknown kinds/actions, unknown query fields and invalid profiles. **Runtime negative testing of all popup actions remains pending.**

## Website scrollbar feasibility

The pinned Tauri dependency exposes `WebviewBuilder::scroll_bar_style(ScrollBarStyle::FluentOverlay)`; Wry configures WebView2's native `ScrollBarStyle` before the environment is created. Microsoft documents Fluent overlay scrollbars as an adaptive overlay style that draws over page content. This is a supported native mechanism; it does not require site script/CSS injection or browser flags. The pinned Tauri API documents support for WebView2 Runtime **125.0.2535.41 or newer**; older runtimes ignore the setting. The same style is applied to every app WebView builder sharing a data directory.

References: [Tauri 2.13.0 `WebviewBuilder::scroll_bar_style`](https://docs.rs/tauri/2.13.0/tauri/webview/struct.WebviewBuilder.html#method.scroll_bar_style), [Microsoft WebView2 feature overview](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/overview-features-apis?tabs=dotnetcsharp), [Microsoft `ScrollBarStyle` API](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/winrt/microsoft-web-webview2-core/corewebview2environmentoptions?view=webview2-winrt-1.0.2651.64).

**Finding:** the native style provides the requested overlay/auto-hide direction for third-party pages, without consuming a permanent scrollbar gutter. It offers no documented exact 3–4 logical-pixel thumb-width control. The thumb thickness, adaptive visibility, dragging and accessibility remain runtime-dependent and **PENDING** on the owner's WebView2 runtime. Shell and bundled reader local CSS retain their restrained low-visibility treatment. The browser-host API cannot promise a precise 3–4 px appearance, so that exact visual target is not claimed.

## Reddit narrow columns

The owner accepts the observed clipping as likely caused by Reddit's own responsive layout. No additional site-specific workaround is planned. Flexible column resizing and Focus mode remain the practical mitigation. Existing non-forced width guidance is preserved where applicable. This accepted website limitation is distinct from native geometry validation; any unresolved shell/WebView alignment issue remains in the D6 ledger.

## Validation results

| Check | Result | Evidence / limits |
|---|---|---|
| Root cause is native surface clipping, not CSS stacking | **PASS (source diagnosis)** | Fixed-height shell and sibling native WebView geometry inspected. |
| All listed menu entry points use owned native popups | **PASS (source)** | Workspace, column, profile, add, manager and settings routes use native popup windows. |
| Popup route allowlist and shell-only capability regression | **PASS (automated source tests)** | `cargo test --locked`: 20 passed, 0 failed. Remote native runtime interaction remains pending. |
| Escape, outside-click and focus restore implementation | **PASS (source)** / **PENDING (runtime)** | Escape routes close; blur closes; shell restores trigger focus. |
| Positioning at monitor edges, scale and multi-monitor movement | **PASS (source geometry)** / **PENDING (runtime)** | Client coordinates are DPI-scaled and clamped to current monitor work area. |
| WebView2 overlay scrollbar capability | **PASS (documented capability)** | FluentOverlay native setting is configured on all WebView builders. |
| 3–4 px exact website thumb width and accessibility interaction | **PENDING** | API documents no fixed thickness; verify actual runtime behavior. |
| Owner-verified blue palette and divider resize behavior | **PASS — owner verified** | Results above; no redesign applied. |
| Login persistence after restart | **PENDING** | Not repeated. |
| Toolbar visibility recovery | **PENDING** | D6.1 runtime check remains open. |
| RSS security/lifecycle checks | **PENDING** | RSS remains unavailable for ordinary use until essential gates pass. |
| D6 performance benchmarks | **PENDING / NOT STARTED** | No benchmark was launched. |
| Privacy-safe screenshots | **PENDING** | Current runtime window was not safely targetable in the prior agent session; no owner feed imagery used. |

## Build and regression checks

- `cargo fmt --all -- --check`: **PASS** after formatting.
- `cargo test --locked`: **PASS**, 20 application tests, 0 failures; helper binaries contain no unit tests.
- JavaScript syntax checks (`web/app.js`, `web/shell-popup.js`, `web/settings-popup.js`): **PASS** (`node --check`).
- `git diff --check`: **PASS**.
- `cargo build --release --locked --offline`: **PASS**. Current executable: `D:\Projekte\Polydeck+\target\release\polydeck-plus.exe` (14,078,976 bytes; build timestamp 2026-12-06 19:11:19 UTC).
- Native runtime popup/scrollbar behavior: **PENDING**; do not infer a runtime pass from source or unit tests.

## Review decision

D6.2B implementation is ready for owner review. The confirmed menu composition defect has a native-window correction, and the pinned WebView2 API provides a safe adaptive overlay scrollbar option. Normal-host validation is still needed for native popup behavior and the actual scrollbar experience. Do not claim Product GO or full Technical GO. After the owner confirms the menu fix, continue toward D6.3 integration, performance and final QA; do not start the full benchmark before that confirmation.

## Host-side check

Use only the repository's disposable runtime launcher after building the release executable:

```powershell
cargo build --release --locked --offline
cargo run --release --bin d6_1_runtime_launcher
```

The launcher selects disposable configuration, cache, diagnostics and profile roots under `target/`; it does not set or replace `LOCALAPPDATA`. In the fixture app, open each workspace, column, profile, Add Column and settings popup; verify each stays above fixture WebViews and within monitor edges. Test keyboard Tab/Shift+Tab, Escape, outside-click dismissal and focus return at 100% and 150% scaling, after moving/resizing the main window, and on each available monitor. Inspect the Fluent overlay scrollbar on a controlled external fixture for adaptive visibility, thumb dragging and keyboard scrolling. Do not sign in, use personal profiles, or interact with a Windows security prompt during this check.
