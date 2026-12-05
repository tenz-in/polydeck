# Polydeck+ Technology Comparison

**Snapshot date:** 2026-12-05. “Latest stable” is a point-in-time finding, not a future version pin. The selected stack must be rechecked when implementation is approved.

## Release snapshot

| Technology | Latest stable identified | Engine / implementation | Notes |
|---|---|---|---|
| Tauri | 2.13.0 | Rust core plus system WebView; on Windows, WebView2 | Released 2026-11-28. Rust child-WebView methods require Cargo feature `unstable`; avoid independently pinning Wry. [Tauri releases](https://github.com/tauri-apps/tauri/releases), [Tauri 2.13.0 features](https://docs.rs/tauri/2.13.0/tauri/) |
| Wry | 0.58.2 | Rust library wrapping platform WebViews | Released 2026-11-26; this is also the Wry version included by Tauri 2.13.0. The standalone Wry API evolves independently of Tauri. [Wry release history](https://v2.tauri.app/release/wry/), [Tauri runtime release](https://v2.tauri.app/release/tauri-runtime-wry/v2.13.0/) |
| Microsoft WebView2 | Runtime 158.0.4370.61 | Chromium-based Edge WebView runtime | Stable runtime update dated 2026-12-03. The app can use Evergreen, which updates independently, or package a Fixed Version runtime. [Microsoft Update Catalog](https://www.catalog.update.microsoft.com/Search.aspx?q=webview2+Build), [WebView2 distribution modes](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/evergreen-vs-fixed-version) |
| Electron | 45.6.1 | Bundled Chromium 156.0.8078.129, Node.js 24.23.0, V8 | Stable release dated 2026-12-03. [Electron release](https://releases.electronjs.org/release/v45.6.1) |

## Comparison

| Criterion | Tauri 2 | Wry directly | WebView2 directly | Electron |
|---|---|---|---|---|
| Multi-WebView | Rust `Window::add_child`/`WebviewBuilder` support a native window with several child views. The Rust API requires Cargo feature `unstable`; the JS child-WebView API is also unstable. Capability scope can target individual views. | WebView builders and child webviews are available on Windows/macOS/Linux X11; developer owns windowing, layout, event loop, and app shell. | Multiple controls can share one environment and named profile; direct Win32 integration means more application glue. | Mature multiple `WebContentsView`/webview options. The `<webview>` tag is explicitly not guaranteed to remain available; prefer the supported view APIs where practical. |
| API stability | Tauri 2.13.0 is stable, but required Rust multiwebview entry points are feature-gated as unstable and may break in minor releases. This is the leading technical risk and must pass a Phase C spike. | Lower-level and versioned, but exposes platform differences and has faster-changing native behavior. | Microsoft SDK/API is documented and Windows-specific. Runtime auto-updates may change Chromium behavior under an Evergreen app. | Broad, well-documented API. Major releases track Chromium/Node; current stable version receives short support window relative to a long-lived app. |
| Security | Tauri capability ACL, CSP, and Rust/JS boundary are useful controls. A remote page must match no capability and receive no IPC access. | No app-specific security architecture is supplied; project must create its own safe boundary. | Engine-level WebView2 profile and permission controls are available; app still must secure host integration and external navigation. | Mature sandbox, context isolation, and session permission APIs. More powerful privileged main/preload surfaces require careful configuration. |
| Resource use | Expected lower base footprint than Electron because it uses system WebView2 and avoids bundling a full browser. Multi-site pages still dominate; this is an inference, not a measured guarantee. | Similar system-engine footprint to Tauri, with more native code to maintain. | Avoids bundling Chromium; WebView processes and per-site pages still consume memory/CPU. | Larger installed footprint because Chromium, Node.js, and runtime components ship with app. Per-column resource use still depends on site activity. |
| Deployment | Windows MSI/NSIS bundles; Evergreen WebView2 is normally present on Windows 11. Runtime bootstrap/check is still required for robust installation. | App-specific packaging, signing, and dependency detection. | Native app plus Evergreen prerequisite or Fixed Version payload. | Packaged app includes Electron runtime; straightforward self-contained folder/installer, at higher download/disk cost. |
| Fit for Polydeck+ | **Recommended.** Best balance of Rust preference, small app shell, Windows-native WebView, and available security controls, provided Rust multiwebview passes the spike. | **Fallback within Rust.** Use if Tauri's windowing/runtime layer blocks precise native child-WebView layout or isolation. | **Windows-only fallback.** Use if Wry profile, navigation, or popup APIs prove insufficient and direct COM/Win32 is acceptable. | **Product fallback.** Use if Chromium consistency and mature multi-content/session APIs outweigh the Rust and footprint goals. |

## Evidence and limitations

- Tauri documents `WebviewBuilder`, user-agent configuration, profile/data-directory options, navigation handlers, and window-request handlers. These features do not prove that a particular site's login or UX will work.
- Tauri 2.13.0 documents `Window::add_child` and `WebviewBuilder` as requiring the `unstable` feature, which enables an empty native Window and child-view lifecycle/geometry APIs. Tauri warns this feature may break in minor releases. The JS child-WebView API is also unstable.
- Wry 0.58.2 exposes custom user agent, navigation, permission, and new-window request hooks. Exact behavior differs by operating system and underlying engine.
- WebView2 profiles separate cookies and other storage by profile; controls with the same profile share the profile. Tauri's profile-identifier behavior on Windows is based on named WebView2 profiles.
- Electron `persist:` partitions let pages share a persistent session. Electron recommends sandboxing and context isolation for untrusted pages, and its `<webview>` embed API carries a future-availability caveat.
- There is no apples-to-apples official benchmark for this four-way, multi-site use case. Resource rankings above are deployment/runtime inferences. Record cold start, idle RSS, active RSS, and CPU in the PoC on a named test machine.

## Recommendation

Use **Tauri 2.13.0 + Rust native child-WebView construction with the `unstable` Cargo feature + WebView2 Evergreen on Windows 11**. Use a small local frontend only for workspace chrome. Keep Tauri and its transitive Wry/runtime versions aligned through Tauri's supported dependency set.

Do not make Wry a direct dependency unless the spike demonstrates that Tauri's native API cannot express the required layout or profile lifecycle. Keep Electron as a documented fallback, not as a parallel prototype.

## Primary references

- [Tauri multiwebview capability reference](https://v2.tauri.app/reference/acl/capability/)
- [Tauri Webview API](https://v2.tauri.app/reference/javascript/api/namespacewebview/)
- [Tauri Rust WebviewBuilder](https://docs.rs/tauri/latest/tauri/webview/struct.WebviewBuilder.html)
- [Wry WebViewBuilder](https://docs.rs/wry/latest/wry/struct.WebViewBuilder.html)
- [WebView2 multi-profile support](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/multi-profile-support)
- [WebView2 distribution](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution)
- [Electron web embeds](https://www.electronjs.org/docs/latest/tutorial/web-embeds/)
- [Electron security guidance](https://www.electronjs.org/docs/latest/tutorial/security)
