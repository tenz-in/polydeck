# Polydeck+ Security Architecture

**Status:** Proposed design for a future PoC; no implementation in Phase A.

## Security boundary

Treat every external website, feed, redirect, popup, download, and persisted browser profile as untrusted input. The local workspace shell is trusted application code. The Rust process holds operating-system privileges and is the narrow broker between the shell and native WebViews.

```text
┌───────────────────────────────────────────────────────────────┐
│ Polydeck+ native process (Rust)                               │
│  - allowlisted workspace commands only                        │
│  - URL/scheme validation, profile paths, permission decisions │
│                                                               │
│  ┌──────────────────────┐       no app IPC                    │
│  │ Local shell WebView   │ ───────────────────┐                │
│  │ workspace controls    │                    │                │
│  └──────────────────────┘                    │                │
│  ┌────────┐ ┌────────┐ ┌────────┐             │                │
│  │ remote │ │ remote │ │ remote │  site pages│                │
│  │ view A │ │ view B │ │ view C │             │                │
│  └────────┘ └────────┘ └────────┘             │                │
└───────────────────────────────────────────────────────────────┘
             Separate WebView2 profiles as user chooses
```

## Required controls

### Remote WebViews

- Do not grant remote webviews Tauri capabilities or commands. In addition to omitting remote URL patterns from capabilities, register custom Rust commands in `tauri_build::AppManifest` so the generated ACL can restrict them to the local shell capability. Tauri documents a broader default exposure model for custom invoke-handler commands in bundled local content. [Tauri capabilities](https://v2.tauri.app/security/capabilities/), [Tauri permissions](https://v2.tauri.app/security/permissions/)
- Use Tauri 2.13.0's `unstable` feature only for the required desktop multiwebview API and pin the exact release. Keep the shell capability bound to the `shell` WebView label; do not grant wildcard labels that match remote or popup views.
- Prefer creating site views through Rust, not from remotely influenced JavaScript. Keep the local shell on the app's own origin and external content on normal HTTPS origins.
- Do not expose filesystem, shell, process, clipboard, updater, store, or arbitrary HTTP request APIs to website content.
- Use HTTPS by default. Block `javascript:`, `file:`, `data:`, `tauri:`, `asset:`, and custom schemes in user navigation. Permit only explicitly handled `http:` and `https:` links in site views; route `mailto:` or `tel:` to an explicit system action if later added.
- Intercept top-level navigation and new-window requests. Keep HTTP(S) navigation within the selected view or open it in a managed view; do not silently launch arbitrary protocols.
- Deny camera, microphone, geolocation, notifications, clipboard write, and other WebView permissions in the PoC unless the user starts a feature that needs one and approves it per origin.
- Treat Tauri's `withGlobalTauri` API object as a callable interface, not an authorization boundary. Prove with an external-origin test page that both plugin/core permissions and custom app commands are denied from every site WebView.
- Keep WebView devtools disabled in release builds. Ensure app-owned URL entry does not interpret HTML or scripts.

### Local shell

- Apply a restrictive Content Security Policy to app-owned UI. Load scripts and styles from packaged assets, not third-party CDNs. [Tauri CSP guidance](https://v2.tauri.app/security/csp/)
- Expose only the commands the workspace needs: add/remove/reorder columns, navigate to a validated URL, and select a predeclared profile. Never accept arbitrary filesystem paths or command strings from the frontend.
- Validate and normalize URLs on the Rust side. Reject credentials in URLs, control characters, invalid schemes, and oversized input. Do not claim an origin allowlist makes general browsing safe; users need arbitrary websites.
- Keep app shell and remote site views in distinct labels and capabilities. Ensure an external redirect cannot turn a remote view into the local app origin or acquire local UI privileges.

### RSS and local data

- Fetch only user-requested feed URLs over HTTPS for the PoC. Redirects must be revalidated and limited; block local/private network and loopback destinations to reduce SSRF exposure from feeds.
- Cap response size, redirect count, and fetch timeout. Parse with a maintained Rust parser. Treat descriptions as text; if HTML rendering is later added, sanitize with a reviewed sanitizer and keep it in a remote-like sandbox.
- Do not store feed content unless needed for the active session. No database is required. Treat RSS-provided links and images as remote links, not trusted HTML.

### Profiles and authentication

- Store WebView2 user data in the user's per-app local data directory with normal user ACLs. Do not store cookies or credentials in app configuration or logs.
- Offer a clear profile model: shared profile for columns intended to share website login; separate profile for isolation. Explain that sharing a profile means shared cookies, local storage, cache, and possibly preferences.
- Provide an explicit “clear site data/profile” control in a later phase; do not delete a profile directory while WebView2 is using it.
- OAuth for native app authorization must use the system browser where required. LinkedIn explicitly disallows using an embedded WebView for its native OAuth authorization. [LinkedIn native OAuth](https://learn.microsoft.com/en-us/linkedin/shared/authentication/authorization-code-flow-native), [OAuth 2.0 for Native Apps RFC 8252](https://www.rfc-editor.org/rfc/rfc8252.html)
- Ordinary interactive login to a website inside its site WebView is a different user flow. Do not claim that system-browser OAuth cookies become available to the embedded WebView.

## Threat and response table

| Threat | Primary control | Residual limitation |
|---|---|---|
| Malicious page attempts native command or file access | No Tauri capabilities/bridge on remote views; no privileged preload/script | WebView/browser vulnerabilities remain possible; keep runtime patched. |
| Phishing popup or scheme handler abuse | Validate schemes; inspect new-window requests; explicit external-launch affordance | User can still choose to navigate to a malicious HTTPS page. |
| Site permission prompt abused | Deny by default; add deliberate per-origin grants only when a feature requires them | Some sites may degrade without permissions. |
| Cross-site session leakage | Separate named profiles where accounts should be isolated | Shared profiles intentionally share origin state; tracking across sites is still possible through the web. |
| Feed URL points to local service | HTTPS-only, redirect checks, block local/private destinations, response caps | DNS rebinding and network/environment edge cases require practical testing. |
| Profile data stolen from disk | User account ACLs; never log secrets; OS disk encryption remains user's control | WebView profile storage is not a portable encrypted vault. |
| Runtime regression or known browser flaw | Prefer Evergreen WebView2 security updates; capture runtime version | Automatic engine updates can alter compatibility; fixes depend on OS/runtime servicing. |

## Security acceptance checks for the PoC

1. A remote page cannot call any Tauri command, read local files, or access a local app URL with privileged APIs. Check both plugin/core permissions and application commands registered through `AppManifest`.
2. `javascript:`, `file:`, `data:`, custom protocol, and malformed URL navigations are rejected.
3. Popups, redirects, downloads, and permission requests follow the documented default-deny policy.
4. Shared profile columns retain a test login across restart; a separate profile does not inherit it.
5. Site URLs, cookies, access tokens, and feed bodies never appear in app diagnostic logs.

These are proposed verification gates and have not been run in Phase A.

## Phase C runtime evidence update — 2026-12-05

The following results supersede the Phase A note above for checks actually executed during Phase C:

- **PASS, external-origin limited:** From an `example.com` HTTPS site WebView, a test-only probe found the registered shell command denied, popup creation denied, geolocation denied, navigation to `tauri.localhost` blocked, and `file:` navigation blocked. The probe is gated behind `--phase-c-external-security-probe`; it adds no remote capability or command.
- **PASS, controlled profile fixture:** Site labels A/B shared the intended profile marker while C/D remained isolated. Existing authentication persistence for the user's Bluesky and Reddit profiles was observed after restart without reading credentials, cookies or tokens.
- **PENDING:** Direct external-origin cross-profile negative testing, a longer release-build security matrix, and ordinary-site login persistence.

See the [Phase C final blocker evidence ledger](evidence/phase-c-final-blocker-followup-2026-12-05.md) for test scope, limitations and the current decision gate.

## Final Phase C profile isolation evidence — 2026-12-05

- **PASS, external HTTPS marker isolation:** On `https://example.com`, views A/B shared the expected harmless localStorage marker; view C could not read the A/B marker; view D read the marker from C's isolated profile. The profile root was test-only and outside the repository. No real authentication storage was inspected.
- **PASS, no new remote privilege:** The probe used no new command, Tauri capability, shell bridge, filesystem API, or remote-callable instrumentation. Existing external-origin denials for shell commands, privileged-shell navigation, local files, popups and geolocation remain the evidence for those distinct controls.
- **PARTIAL:** The first marker-probe run closed normally and its dedicated test data was removed after app shutdown. A later geometry-only instance is minimized and awaits normal close; its profile will be removed only after WebView2 exits.
- **PENDING:** Productive website cookie/auth sharing across independently configured real Bluesky and Reddit profile groups is supported by the separate earlier manual restart evidence; broad ordinary-site authentication compatibility remains approved for Phase D. A full release-build security regression matrix is also pending.

See [the final validation ledger](evidence/phase-c-final-validation-2026-12-05.md).
