# Polydeck+ Technical Feasibility Study

**Study date:** 2026-12-05  
**Decision:** Approved baseline for Phase B on 2026-12-05. This is not approval to begin Phase C implementation.

## Executive finding

Polydeck+ is technically feasible as a local Windows desktop workspace. Tauri is the best-fit starting point: it keeps the application core in Rust, renders columns through native WebView2, supports multiple webviews and named profile/session storage, and provides per-webview capability controls. The primary feasibility risk is not drawing columns; it is reliably coordinating multiple WebViews, their profile lifecycle, focus/popups, and site-specific login UX through APIs that remain stable enough for a PoC.

The technical and product outcomes have separate GO gates. A minimal Phase C spike must first prove the native layout, profile behavior, persistence, and isolation. Phase D then evaluates whether the requested Bluesky and Reddit workflows work well enough for daily browsing. If Tauri's Rust API cannot provide reliable same-window child-WebView layout or profile sharing, use direct Wry. If Windows-only WebView2 control details are still blocking, use WebView2 directly. Electron is the final fallback where consistent Chromium behavior matters more than app size and Rust preference.

## Evidence levels

- **Documented capability:** Explicitly described by the project/vendor documentation cited below.
- **Inference:** A design conclusion drawn from documented behavior, but not a vendor guarantee.
- **Validation required:** Must be tested on the selected Windows build, WebView runtime, and real sites during the PoC.

## Platform and runtime findings

### Tauri, Wry, and WebView2

- **Documented:** Tauri 2.13.0 is the latest stable Tauri release identified for this study and includes Wry 0.58.2. The versions move independently; use the compatible runtime/Wry dependency set supplied by Tauri rather than adding a separate Wry dependency. [Tauri releases](https://github.com/tauri-apps/tauri/releases), [Wry release history](https://v2.tauri.app/release/wry/), [Tauri runtime release](https://v2.tauri.app/release/tauri-runtime-wry/v2.13.0/)
- **Documented:** Tauri's Rust WebView builders offer direct URL loading, custom user agent, persistent data directory/profile controls, navigation handling, permission handling, and new-window handling. [Tauri WebviewBuilder](https://docs.rs/tauri/latest/tauri/webview/struct.WebviewBuilder.html), [Wry WebViewBuilder](https://docs.rs/wry/latest/wry/struct.WebViewBuilder.html)
- **Documented:** Tauri 2.13.0 has Rust APIs for multiple webviews in one window, but `Window::add_child`, `WindowBuilder`, and child-view lifecycle APIs require Cargo feature `unstable`. Tauri warns that this feature can introduce breaking changes in future minor releases. Its JavaScript child-WebView API is also unstable. [Tauri 2.13.0 feature docs](https://docs.rs/tauri/2.13.0/tauri/), [Tauri Rust Window API](https://docs.rs/tauri/2.13.0/tauri/window/struct.Window.html), [Tauri Webview API](https://v2.tauri.app/reference/javascript/api/namespacewebview/)
- **Documented:** WebView2 Evergreen is automatically updated and is preinstalled on Windows 11. Fixed Version allows the application to choose the runtime version but requires bundling and updating that runtime. [WebView2 distribution modes](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/evergreen-vs-fixed-version)
- **Inference:** Evergreen is the right default for a local Windows 11 tool because it avoids bundling a second browser and receives browser security updates. It also means the web engine may change between app releases, so the project must keep a small regression checklist.

### Persistent profiles and shared sessions

- **Documented:** WebView2 controls using the same profile share cookies and profile data; multiple profiles under one user data folder isolate browsing state. [WebView2 multi-profile support](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/multi-profile-support)
- **Documented:** Tauri exposes profile identifiers; on Windows these map to named WebView2 profiles under the webview data directory. The same identifier is therefore the candidate mechanism for columns to share a login. [Tauri runtime API](https://v2.tauri.app/release/tauri-runtime/v2.13.0/), [Tauri configuration](https://v2.tauri.app/reference/config/)
- **Inference:** A shared profile should allow same-site columns to reuse normal cookies and local storage, while separate profiles can isolate accounts. It will not import or share the user's Edge browser profile.
- **Validation required:** Confirm in the exact Tauri/Wry version that two child WebViews sharing a profile can be initialized concurrently, retain cookies after restart, and keep separate profile IDs isolated. Validate effects of WebView2 process/profile options, profile folder locking, and clean shutdown.
- **Limitation:** OAuth authorization in the system browser does not automatically transfer that browser's cookies to the app's WebView2 profile. Account login within a website is separate from OAuth-based app authorization.

## Web and site compatibility

### General browser behaviors

- **Responsive pages:** CSS responsive behavior comes from the site. Polydeck+ controls available width; some sites assume a full desktop viewport and may show mobile or cramped layouts in narrow columns. There is no universal way for the host to make third-party pages responsive.
- **Navigation:** Intercept top-level navigations to keep the address bar/history in sync and block dangerous schemes. Do not rewrite URLs or inspect page content.
- **Pop-ups:** Wry/Tauri exposes a new-window request callback. The PoC should route normal HTTP(S) links to a managed new column or the system browser, and reject unapproved schemes. Site behavior around OAuth, downloads, and payment popups requires validation.
- **Custom user agent:** Technically supported. Keep the native default for the PoC; changing it can create site incompatibilities and may misrepresent the browser. Do not use it to evade restrictions.
- **Generic compatibility:** A WebView2 page generally behaves like an Edge/Chromium page, but extension support, browser UI, sync, password-manager integration, and some privileged browser APIs differ from full Edge. Treat website compatibility as best effort.

### Named services

| Site | Feasibility assessment | Known/documented constraints | PoC validation |
|---|---|---|---|
| Bluesky | **Likely compatible for ordinary web browsing; validation required.** | It is a modern web app and will inherit WebView2 compatibility. No official blanket guarantee for third-party embedded WebViews was found in the reviewed sources. Login and WebAuthn/passkey prompts may behave differently from Edge. | Load, sign in, restart, verify retained session, test navigation and responsive widths. If the site rejects or degrades the embedded client, provide “Open in default browser”; do not alter the user agent to bypass it. |
| Reddit | **Possible but uncertain.** | Modern web app behavior and anti-abuse/rate controls can change. Reddit's developer terms apply to API access; Polydeck+ will not call those APIs or scrape. The site may present checkpoints or deny embedded clients. [Reddit Developer Terms](https://redditinc.com/policies/developer-terms) | Manual load/sign-in/restart and ordinary navigation only. Record site-provided checkpoint/error states; don't automate around them. |
| LinkedIn | **Web browsing may work; native OAuth inside a WebView is not permitted by its guidance.** | LinkedIn requires native apps to use the operating system's default browser for OAuth authorization, not an embedded browser/WebView. [LinkedIn native OAuth flow](https://learn.microsoft.com/en-us/linkedin/shared/authentication/authorization-code-flow-native) | Validate ordinary LinkedIn site browsing without promising login compatibility. If the app ever adds its own LinkedIn OAuth integration, launch system browser and use the documented loopback redirect flow; that integration is outside the current scope. |

Site behavior is controlled by each provider and may change without app updates. No compatibility claim should be made based only on a successful load today.

## RSS-reader integration

RSS/Atom is feasible without an external service, database, or social API. It is a planned Phase D feature after the core WebView architecture passes Phase C. Do not add a feed parser, HTTP client, or RSS-specific dependency to the initial technical spike. A later native feed column can fetch user-supplied feed URLs over HTTPS, parse RSS 2.0/Atom (and optionally JSON Feed), and render title, source, time, and link in the local app UI. RSS 2.0 and Atom have published specifications; the Rust `feed-rs` crate supports Atom, RSS, and JSON Feed. [RSS 2.0 specification](https://www.rssboard.org/rss-specification), [Atom RFC 4287](https://datatracker.ietf.org/doc/html/rfc4287), [feed-rs](https://docs.rs/feed-rs/latest/feed_rs/)

Feed support is opt-in and URL-based. Some publishers do not provide feeds; feeds may omit full article bodies or require authentication; remote images and HTML descriptions must be treated as untrusted content. PoC should render sanitized/plain-text summaries and open item links in a WebView or system browser. Fetching is direct from the user's machine and must honor publisher-provided rate limits; there is no scraping fallback.

## Resource and footprint assessment

Tauri/Wry + WebView2 is expected to have a smaller application package and baseline than Electron because WebView2 is a system runtime rather than a Chromium copy shipped per app. This is an **inference**, not an app-specific performance result. Several live web apps can still use substantial RAM and CPU; page activity, video, ads, animations, and background timers dominate.

Use a repeatable local benchmark in the PoC: cold start, shell idle, one/four blank webviews, one/four representative loaded pages, 15-minute idle, and 15-minute active scroll. Capture private working set/RSS, CPU, and startup time. Report medians and the exact machine/runtime versions. Avoid claiming a resource advantage until these numbers exist.

## Deployment and portability

- **Recommended default:** Signed or unsigned MSI/NSIS install for the PoC; user settings/profile data in the user's local application data folder; WebView2 Evergreen dependency check on launch/install.
- **Portable folder:** Technically plausible as an unpacked Tauri build plus assets when WebView2 Evergreen is present. The app's profile must still go to a writable user-data directory. A true “carry the browser profile beside the EXE” mode needs opt-in, explicit writable-path handling, and should not be the default because folders may be read-only or synchronized.
- **Offline/fully self-contained:** WebView2 Fixed Version can travel with the application, but increases package size and makes the app responsible for runtime updates and security fixes. A portable build is not automatically a self-contained browser.
- **Electron:** More straightforward self-contained folder deployment because Electron bundles Chromium and Node, but ships a substantially larger runtime and requires regular framework upgrades.

## Major risks and mitigations

| Risk | Impact | Mitigation / decision gate |
|---|---|---|
| Tauri unstable Rust child-WebView API | Minor-release API churn or unusable multi-column layout | Pin Tauri 2.13.0; keep the spike minimal; exercise add/remove/resize/focus before Phase D. Fall back to Wry if the maintenance cost is unacceptable. |
| Site blocks or degrades embedded view | One or more named sites unavailable | Best-effort support, clear “open externally” action, no evasion. |
| Profile sharing differs from expectation | Repeated login or unintended account sharing | Verify profile IDs, persistence, and isolation before selecting model. |
| Remote content reaches app IPC | Local app compromise | Give remote webviews zero capabilities; keep local shell and external origins separate; verify no bridge is injected. |
| Evergreen runtime changes | Regression after browser update | Test latest stable WebView2 on a recurring manual matrix; offer diagnostics for runtime version. |
| Many live pages increase memory | Poor responsiveness on modest hardware | Limit default columns, allow suspend/close, benchmark before raising limits. |
| Portability conflicts with profile storage | Lost state or write failures | Default to per-user profile location; portable state is a separate explicit option. |

## Independent decision gates and fallback order

Technical GO covers native view geometry/lifecycle, shared and isolated profiles, persistence across restart, and remote-content isolation. Product GO covers usable Bluesky personal timeline and multiple lists/custom feeds, Reddit home feed, persistent ordinary website authentication, and daily-usable narrow layouts. LinkedIn is optional. See [POC_SPECIFICATION.md](POC_SPECIFICATION.md) for measurable criteria.

1. **Primary:** Tauri 2.13.0 with its `unstable` Rust multiwebview feature + WebView2 Evergreen, Windows 11 only for the PoC.
2. **Fallback A:** Direct Wry if Tauri's window/runtime abstractions obstruct needed child-WebView geometry, lifecycle, or event routing.
3. **Fallback B:** Direct WebView2 host if Wry lacks a required profile or popup control, accepting Windows-specific COM code.
4. **Fallback C:** Electron if consistent Chromium behavior and mature content-session controls prove more valuable than runtime footprint and Rust preference.

Proceed to Phase C only after the Phase B detailed design is reviewed and approved. The separate technical and product gates are in [POC_SPECIFICATION.md](POC_SPECIFICATION.md).
