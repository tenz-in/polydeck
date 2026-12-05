# Polydeck+ Phase B: PoC Approval and Detailed Design

**Status:** Prepared for review  
**Date:** 2026-12-05  
**Scope:** Design only. Stop at the Phase B exit gate; Phase C implementation has not started.

## 1. Design decision

Use a single Tauri native window containing a small local control WebView and one to four independent remote site WebViews. Create and position child views from Rust through Tauri's Wry runtime. Use WebView2 Evergreen on Windows 11. Keep workspace settings as a small local JSON file; use WebView2 profile storage for site cookies and browser state. There is no backend or database.

This is a deliberate technical risk: although Tauri 2.13.0 is a stable release, the Rust multiwebview entry points require Tauri's **`unstable` Cargo feature**, which Tauri warns may break in a minor release. Phase C must prove the exact APIs before Phase D work. The decision fallback order stays **Tauri → Wry → direct WebView2 → Electron**.

## 2. Exact dependency and runtime baseline

Versions below are the latest stable releases identified for the 2026-12-05 study snapshot. Recheck them before Phase C; do not float versions during the spike.

| Component | Phase C pin or baseline | Use and notes |
|---|---|---|
| Rust compiler | Rust 1.92.0 minimum; pin the exact tested stable toolchain in the repository | Tauri 2.13.0 and the matching Wry line declare MSRV 1.92. |
| `tauri` | `=2.13.0` | Keep default features enabled so the Wry runtime is enabled; add feature `unstable` for desktop child WebViews. |
| Tauri runtime/Wry | Tauri 2.13.0 resolves Wry `0.58.2` | Transitive dependency. Do not add a direct Wry dependency or force a different Wry version in the Tauri spike. Commit `Cargo.lock`. |
| `tauri-build` | `=2.8.0` | Build dependency. Use `try_build` with `AppManifest` to register the exact custom-command ACL. |
| `tauri-cli` | `2.13.0` | Pin the Rust CLI tool, e.g. install with `cargo install tauri-cli --version 2.13.0 --locked`. |
| WebView2 Runtime | Evergreen; benchmark snapshot `158.0.4370.61` | Runtime is serviced separately and auto-updates. It is not pinned/bundled by the app. Record the actual runtime version per run. |
| Frontend | No framework and no npm runtime dependency | Packaged static HTML/CSS/JavaScript. `withGlobalTauri: true` avoids a JS API package; its presence is never treated as authorization. ACL permissions control every command. |
| `tauri-plugin-opener` | `=2.7.3`, Phase D only if external-browser launch remains in scope | Not part of the Phase C spike. Add only for explicit user-requested HTTP(S) “open externally”; grant the opener URL permission only to the shell. |
| RSS/Atom parser | None in Phase C | RSS/Atom remains planned Phase D work. Review and pin a parser only after Technical GO. |

The exact transitive crate graph is fixed by `Cargo.lock`, not by a manual Wry pin. WebView2 Evergreen is intentionally outside that lockfile. Avoid `devtools`, asset-protocol, filesystem, shell, and updater features/plugins in the initial spike unless an acceptance criterion proves one is needed.

Pinned manifest shape for the spike:

```toml
[dependencies]
tauri = { version = "=2.13.0", features = ["unstable"] }

[build-dependencies]
tauri-build = "=2.8.0"
```

Tauri's default features remain enabled here; `wry` is enabled by default. Commit `Cargo.lock` and use the pinned CLI for builds.

### Required features and maintenance implications

In the Tauri dependency, retain the default `wry` feature and enable `unstable`. Tauri 2.13.0 documents the following as part of that feature: `WindowBuilder`/`Window::builder`, `WebviewBuilder`, `Window::add_child`, child `Webview` management, `set_auto_resize`, and accessors for native windows and webviews. The desktop multiwebview API is unavailable without it. A disabled feature can therefore make the proposed architecture impossible to compile; it cannot be treated as an optional optimization. [Tauri 2.13.0 feature list](https://docs.rs/tauri/2.13.0/tauri/), [Tauri `Window::add_child`](https://docs.rs/tauri/2.13.0/tauri/window/struct.Window.html)

Contain calls to unstable APIs in one small module (for example, `native_views.rs`) and keep the rest of the app using simple site-column state. This is a narrow compatibility seam, not a general-purpose WebView framework. On every Tauri/Wry update, recheck compilation, profile behavior, bounds, z-order, focus, close, and security before accepting the update.

## 3. Minimal application architecture

```text
Tauri/Rust process
├── One empty native `Window` (label: workspace)
├── Child WebView: local shell (label: shell; toolbar/column selector only)
├── Child WebView: remote site A (label: site-a; no capability)
├── Child WebView: remote site B (label: site-b; no capability)
├── Child WebView: remote site C (label: site-c; no capability)
└── Child WebView: remote site D (label: site-d; no capability)
```

- **Shell:** One small, bundled local HTML view for URL entry, column selection, profile choice, and navigation buttons. It does not render remote site DOM or transform site content.
- **Site content:** Each site uses its own native child WebView with an ordinary HTTP(S) URL. Keep the views as direct pages; do not inject site scripts, scrape, or add browser automation.
- **Layout:** Reserve a shallow top band for the shell. Place native site views in equal-width slots beneath it. On window resize, Rust computes logical-pixel bounds and calls `Webview::set_bounds`. Below 900 px client width, switch to one selected page at the available site area and hide the other views; the shell also offers this selected-view mode at wider widths. Do not rely on proportional `set_auto_resize` to produce a responsive column grid.
- **State:** Keep a small JSON workspace record in Tauri's app-local-data directory (column URL, order, stable profile ID, selected column). No SQL/embedded database. Do not place cookies, passwords, or auth tokens in this record.
- **Native state:** Keep the `Window` and child `Webview` handles in the single Rust application state needed to manage their lifecycle and bounds. Avoid a plugin layer or reusable abstraction framework.

The shell and remote views share a native parent window but not an authorization boundary. Capability matching must use exact WebView labels; do not use a wildcard that also matches `site-*` or pop-up labels.

## 4. Child-WebView lifecycle

1. During app setup, build one empty `Window` with a stable label. Create the local `shell` child first with `WebviewBuilder::new(..., WebviewUrl::App(...))`.
2. Restore up to four site descriptions from the local workspace JSON and create one child per site with `WebviewUrl::External(https_url)`.
3. Assign deterministic app-owned labels unrelated to hostnames. Retain each returned `Webview` handle with its slot and profile ID.
4. On add/remove/reorder or client-area resize, compute all bounds once, then apply `set_bounds` to each child view. Focus the selected site explicitly. On close, call `Webview::close` and remove only the closed handle/slot.
5. On app shutdown, stop restoring transient popups; let WebView2 flush its profile and close normally. Never delete a live profile directory.

**Threading caveat:** The Tauri Windows documentation warns that creating windows synchronously in commands or event handlers can deadlock WebView2. The Phase C harness must keep window creation in app setup and verify the supported context for adding/removing child views. If dynamic `add_child` must be marshalled to Tauri's main thread, do that explicitly and never hold the workspace-state lock across a native WebView call. [Tauri Window API](https://docs.rs/tauri/2.13.0/tauri/window/struct.Window.html)

## 5. Profile and session design

- Use the Tauri `WebviewBuilder::profile_identifier([u8; 16])` API, available in the pinned release. Windows maps this identifier to a WebView2 named profile stored under the view's data directory. Views with the same identifier share browsing data; different identifiers are isolated. [Tauri 2.13.0 `profile_identifier`](https://docs.rs/tauri/2.13.0/tauri/webview/struct.WebviewBuilder.html), [WebView2 multi-profile support](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/multi-profile-support)
- Use the same app-owned data directory and same profile identifier for columns that should share site authentication. Use a different stable identifier for an isolated profile. Do not generate new profile identifiers on each launch.
- For Phase C, use two stable test profile IDs: `shared` and `isolated`. Persist only these IDs and site URLs in the JSON workspace record. App-local WebView2 profile files hold cookies/storage under the normal Windows user account ACL.
- For Phase D, profile IDs must remain stable across restarts and be user-selectable per column. Removing a profile is an explicit later action, performed only after its views close.
- Log in manually in the site WebView. A WebView2 profile does not import Edge's login state. Ordinary website login is distinct from native OAuth authorization; LinkedIn native OAuth must use the system browser.
- Validate that two views using the same ID share a session and a view using the other ID does not. Validate that cookies survive application restart. Use clean test profiles when checking permission prompts because WebView permission choices may be persisted by the browser profile.

Tauri exposes the relevant Rust builder hooks in 2.13.0: `profile_identifier`, `data_directory`, `on_navigation`, `on_permission_request`, and `on_new_window`. `on_permission_request` handles new permission requests; a previously persisted site decision may be applied by WebView2 without invoking the handler again. These controls are documented; their exact interaction for child views and target sites is a Phase C check. [Tauri 2.13.0 WebviewBuilder](https://docs.rs/tauri/2.13.0/tauri/webview/struct.WebviewBuilder.html)

## 6. Security boundary and capability configuration

### App command ACL

The local shell may need a few native actions: `get_workspace`, `navigate_site`, `set_active_site`, and `set_column_layout`. Register the exact command list with `tauri_build::AppManifest::commands` so Tauri generates `allow-<command-kebab-case>`/`deny-<command-kebab-case>` ACL permission identifiers (for example, `set_active_site` becomes `allow-set-active-site`; the ACL still names the command itself with underscores). Do not add an unrestricted command such as `eval`, arbitrary path access, shell execution, or arbitrary URL scheme launch. Tauri documents `AppManifest` as its way to generate per-command permissions. [AppManifest](https://docs.rs/tauri-build/2.8.0/tauri_build/struct.AppManifest.html), [Tauri build customization](https://docs.rs/tauri-build/2.8.0/tauri_build/)

Illustrative build-time registration (names are the complete allowlisted command surface, not an open-ended command dispatcher):

```rust
fn main() {
    let attrs = tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "get_workspace",
            "navigate_site",
            "set_active_site",
            "set_column_layout",
        ]),
    );
    tauri_build::try_build(attrs).expect("tauri build setup failed");
}
```

### Capability mapping

- Define one local shell capability with `webviews: ["shell"]` and only the generated allow permissions for the small app command list. The shell is the only view allowed to call app commands.
- Configure `app.security.capabilities` to select only the reviewed shell capability; Tauri otherwise discovers capability files under the capabilities directory automatically.
- Add no capability matching `site-*`, no remote URL capability, and no broad `windows: ["*"]` entry. Remote pages get no Tauri IPC access.
- Keep the local UI origin and external HTTPS origins distinct. Do not navigate a remote site view to an app URL or expose the custom app protocol to a site page.
- Do not add an initialization script or Tauri bridge manually to remote content. If `withGlobalTauri` exposes an API global in a remote child, that grants no authority: remote URLs must match no capability and command attempts must be rejected by the ACL. The spike must verify this against Tauri 2.13.0.
- If Phase D uses `tauri-plugin-opener`, expose only `opener:allow-open-url` to the shell and validate HTTPS before calling it. Do not allow remote site views to invoke opener commands.

Capability shape (with only the generated permissions the shell needs):

```json
{
  "identifier": "workspace-shell",
  "webviews": ["shell"],
  "permissions": [
    "allow-get-workspace",
    "allow-navigate-site",
    "allow-set-active-site",
    "allow-set-column-layout"
  ]
}
```

### Navigation and permissions

- `on_navigation` permits only valid HTTP(S) destinations in site views; reject `file:`, `data:`, `javascript:`, app/custom schemes, and malformed URLs.
- `on_permission_request` defaults camera, microphone, geolocation, notifications, clipboard, and other unneeded permissions to deny. If a target-site feature later requires one, add an explicit user decision and origin binding; do not globally allow it.
- `on_new_window` denies popups during the Phase C spike. Phase D may create a managed same-profile window for HTTP(S) popup flows if the product tasks require it; all such windows remain without shell capabilities. Custom protocols remain denied.
- Keep release devtools off. Never log cookies, access tokens, full authenticated query strings, or page content.

## 7. Technical spike sequence

The Phase C spike is intentionally small and adds no RSS dependency.

1. **Build and geometry:** Pin the tabled versions, enable `unstable`, create an empty native window, shell child, and four controlled web test pages. Verify bounds, DPI conversion, focus, z-order, add/remove, narrow selected-view mode, resize, and clean shutdown.
2. **Profiles and persistence:** In two child views, log in manually to the same ordinary test site using the shared ID; verify shared session and restart persistence. Verify the isolated ID remains logged out. Verify clear-profile behavior only after every associated view is closed.
3. **Navigation and permissions:** Validate HTTP(S) navigation, redirects, blocked schemes, denied permissions, and denied popups. Check whether stored permission decisions bypass the new-request callback.
4. **Isolation:** Use a non-shipping test page on an external origin to attempt access to local shell commands and local files. Verify remote views have no matching capability or command access. Keep the test fixture out of the product package.
5. **Initial benchmark:** Compare Edge and the harness using the methodology below. Record failures and API caveats. Do not implement the product workflows or RSS in this spike.

Each step records exact `rustc`, Cargo lockfile, Tauri CLI, Tauri/Wry, Windows build, Edge, and WebView2 runtime versions.

## 8. Test and benchmark environment

### Proposed primary machine

Use the current Windows 11 Home 25H2 x64 machine as the baseline unless Phase B review selects another: Intel Core i5-10500H, 16 GiB RAM, Intel UHD integrated graphics and NVIDIA GeForce RTX 3050 Ti, with a 1920×1200 display at 150% scaling. Record the exact Windows build, Edge/WebView2 version, GPU mode, power mode, and available memory at each run. Keep the machine on AC power and close unrelated high-memory apps.

Use the same machine, display size, window size, scaling, network, power mode, and browser engine version for Polydeck+ and Microsoft Edge. At snapshot date, the latest stable WebView2 Runtime found is 158.0.4370.61; Evergreen may update before testing, so the measured version is authoritative. [Microsoft Update Catalog](https://www.catalog.update.microsoft.com/Search.aspx?q=webview2+Build)

### Comparative benchmark

Use the same URLs and equivalent manually authenticated account state in Edge and Polydeck+. Re-authenticate through each product's normal login flow; do not copy profile folders or cookies. Keep the pages, viewport, DPI, network, visibility, and workload identical.

Benchmark 1, 2, and 4 simultaneous site views/tabs using a fixed ordered page set (Bluesky timeline/list, Reddit home, ordinary authenticated site). Run 10 cold starts and 10 warm starts per product and view count. After each load, wait five minutes, capture five minutes settled idle, then capture 15 minutes of the same standardized active browsing actions. Run the 4-view/four-tab scenario for two hours for stability. Repeat each scenario three times and report median, range, and outliers.

Measure:

- Cold and warm launch-to-interactive time.
- Total **process-tree** private working set and peak memory. Include the Polydeck+ host and its WebView2 renderer/GPU/network processes; include Edge and all Edge renderer/GPU/network processes.
- Mean and peak CPU in idle and active windows.
- One, two, and four website views/tabs, each at the same URLs and equivalent login state.
- Crash/hang/recovery count and manual task completion.
- Responsiveness: shell action to visible navigation start and layout completion, median and p95 over at least 30 actions per run.

To separate shell/runtime overhead from site cost, first measure each application with its shell only, then with one/two/four blank views/tabs, then with loaded sites. For each count, estimate site-induced use as `loaded-site resource − matching blank-view resource`. Report shell/blank-view overhead, the estimate, and actual total. Process sharing makes attribution approximate; do not present the estimate as exact per-page accounting. Save raw one-second samples and event markers to CSV. See [POC_SPECIFICATION.md](POC_SPECIFICATION.md) for retained provisional limits: four-view idle process-tree private working set ≤1.2 GB and active mean CPU ≤35% over the final five minutes, excluding video.

## 9. Technical and product acceptance criteria

### Technical GO

All four technical outcomes must pass:

1. Native multi-WebView geometry and lifecycle work reliably: four views, focus, add/remove, reorder, resize, narrow selected-view mode, and a 30-minute run without crash or blank/stale view.
2. Shared and isolated profiles work correctly: same ID shares site session; different ID remains isolated.
3. Authentication persists across app restarts in at least two ordinary site sessions.
4. Remote content cannot invoke app commands, read local files, or obtain privileged capabilities.

Also retain technical thresholds: two-hour stability run; startup median ≤4 seconds over 10 cold launches; four-view idle process-tree private working set ≤1.2 GB; active process-tree mean CPU ≤35% over final 5 minutes. Record comparative Edge measurements regardless of pass/fail. See detailed gates in [POC_SPECIFICATION.md](POC_SPECIFICATION.md) and security checks in [SECURITY_ARCHITECTURE.md](SECURITY_ARCHITECTURE.md).

### Product GO

Evaluate only after Technical GO. All must pass:

- Bluesky personal timeline loads and remains authenticated; user can open posts and return.
- At least two existing Bluesky lists/custom feeds are reachable and usable.
- Reddit personal home feed loads and remains authenticated; user can open a post and return.
- Two ordinary website logins persist across app restart.
- At 1280×720, user can reach each column and complete at least three of four representative browse tasks without layout-related failure. At 1920×1080, four-column browsing remains operable.

LinkedIn is optional; ordinary login may be attempted, but any native LinkedIn OAuth remains outside scope and must use the system browser. A page that is blocked/checkpointed by its provider is recorded honestly; do not work around it.

## 10. Explicit fallback triggers

1. **Tauri → Wry:** The Tauri `unstable` child-view APIs cause unacceptable API churn or cannot reliably satisfy bounds/lifecycle/profile/security criteria, while Wry can. This removes the Tauri windowing/ACL layer and increases the app's native integration responsibility.
2. **Wry → direct WebView2:** Required Windows profile, permission, navigation, or popup controls are missing/incorrect in Wry, and direct WebView2 can supply them. Accept a Windows-only COM/Win32 host and its maintenance burden.
3. **Direct WebView2 → Electron:** Chromium consistency or mature content/session control is a hard product requirement that the native WebView route cannot satisfy. Accept bundled Chromium/Node footprint and framework update responsibility.
4. **Stop:** The security boundary cannot be demonstrated, or the requested site workflows require evading provider restrictions.

## 11. Phase B exit gate

Phase B is complete when this design and the refined Phase A documents have been reviewed and approved. No Phase C code, RSS dependencies, or functional product UI should begin before that approval. The sequence of phases remains A: Technical Feasibility Study; B: PoC Approval and Detailed Design; C: Technical Spikes; D: Functional PoC; E: Post-PoC Decision.
