# Polydeck+ Phase D Detailed Design

**Status:** D1 visual direction accepted; D2 and D3 owner-accepted; D4 core workflows owner-verified with listed product checks pending; D5 conditionally accepted for D6 with RSS disabled until essential runtime validation; D6.1 UX implementation is at review with native runtime checks pending; D6–D7 remain pending.

**Platform:** Windows 11 desktop first  
**Principles:** Reading-first, local-first, minimal dependencies, native website rendering  
**Phase C decision:** **CLOSED — Conditional Technical GO.** Full Technical GO remains pending the D6 requirements in this design.

## Design decision and boundaries

Retain the approved Rust + Tauri 2.13.0 + native WebView2 architecture. Use one native parent window, a small bundled local shell WebView, and one to four native child WebViews for direct HTTP(S) website content. Keep workspace configuration in local JSON and authentication data in persistent WebView2 profiles. There is no backend, database, social API, scraping, synchronization, or dedicated publishing feature.

Tauri's desktop multi-WebView APIs remain behind the existing `unstable` feature and are a maintenance risk. Introduce only the narrow `native_views.rs` compatibility module described below; do not add a WebView framework or speculative cross-platform layer. Preserve the fallback order **Tauri → Wry → direct WebView2 → Electron**; no fallback is justified by current evidence.

Existing website-provided interactions remain available inside their native WebViews. Polydeck+ adds no dedicated posting, commenting, reaction, or cross-posting flows. LinkedIn remains optional future exploration.

## Pinned baseline and dependency policy

| Component | Baseline / decision |
|---|---|
| Rust toolchain | Phase C recorded Rust/Cargo 1.99.1 on `x86_64-pc-windows-msvc`; Phase B's minimum is Rust 1.92.0. Confirm the toolchain file/CI pin before implementation. |
| Tauri | `=2.13.0`, default Wry runtime plus the required `unstable` feature for Rust child-WebView APIs. |
| Tauri build | `tauri-build =2.8.0`. |
| Tauri CLI | `2.13.0` when used; keep CLI/build tool aligned with the pinned Tauri baseline. |
| Direct Rust dependency | `url =2.5.9` for URL parsing/validation. |
| Wry | `0.58.2` resolved through the locked Tauri graph; do not add a direct Wry dependency or independently float it. |
| WebView2 | Evergreen runtime on Windows. Record the actual runtime and Edge version for every D6 benchmark. |
| Shell UI | Bundled static HTML/CSS/JavaScript; no frontend framework or npm runtime. |
| Workspace data | Versioned local JSON; no database. |
| License | Preserve the project's Apache License 2.0; review compatibility and required notices for any newly approved dependency. |
| RSS/Atom | Owner-approved exact feed-rs/ureq/quick-xml/windows-sys pins are integrated through the D5 spike crate; see the D5 acceptance report. |

Commit `Cargo.lock` and keep the above pins unchanged unless a reviewed compatibility or security issue requires a version update. Keep filesystem, shell, updater, asset-protocol, and devtools capabilities out of remote WebViews. Add an opener plugin only if D1/D2 acceptance requires an explicit user-initiated “open externally” action and the shell-only permission can be narrowly scoped.

## Minimal application architecture

```text
Tauri / Rust process
└── Native parent window: workspace
    ├── Local bundled WebView: shell (the only privileged label)
    │   └── Compact workspace bar, column headers, local settings and edit panels
    └── Native site WebViews: site-a ... site-d (no Tauri command capability)
        └── Direct HTTP(S) pages with persistent WebView2 profile assignments
```

The local shell owns workspace controls and sends narrowly validated requests to Rust. Rust owns column state, workspace JSON, profile assignment, navigation policy, and native child handles. Each site WebView renders its URL directly. It does not inject scripts into websites, extract page content, or call a platform API.

### `native_views.rs` compatibility boundary

Place only unstable Tauri/Wry child-WebView operations in `native_views.rs`:

- Create a site WebView from a validated external HTTP(S) URL and approved profile configuration.
- Set logical-pixel bounds and visibility.
- Focus or navigate a child view when requested by trusted shell state.
- Close a child and release its retained handle.
- Coordinate the reviewed parent shutdown path.

Keep workspace rules, JSON persistence, URL policy, and product state outside this module. Avoid holding application-state locks while invoking native operations. Use the async/separate-thread pattern required by the pinned Tauri API for operations that can deadlock, including child creation on Windows. On a Tauri/Wry upgrade, review this module and rerun the D6 child-view geometry, focus, close, profile, and security regression checks before accepting the upgrade.

## D1 — Application Shell and UI/UX

### Approved direction and scope

The owner approved a content-first, desktop-first shell: restrained neutral surfaces, compact icon-based controls, consistent tokens, and Light/Dark/System themes. Keep native website content independent of shell styling. The bundled shell remains static HTML/CSS/JavaScript without a frontend framework.

Use two in-app shell rows totaling a target of 68 logical pixels: a 36 px workspace bar and a 32 px column-header row. Use 4 px visual column dividers with a larger hit region when divider resizing is implemented in D2. Keep the standard Windows non-client title bar and its native system controls above these rows. Runtime testing showed frameless borders were occluded by native child WebViews during resize; the native frame preserves working Windows resize/snap/accessibility behavior and avoids adding window-control permissions. The 68 px target applies to product shell chrome; the OS-managed title bar is additional host chrome. Remote site WebViews retain no Tauri command, window, filesystem, shell, updater, devtools, or asset-protocol privileges.

The workspace bar includes Polydeck+ identity, a workspace selector, add-column action, layout control, and settings. Standard minimize/maximize/restore/close controls remain in the native Windows title bar. Settings now open in a compact owned native popup anchored to the settings control; it does not expand the content area. The popup has a bundled local reader WebView with no shell capability. It sends only allowlisted theme and toolbar-visibility actions through a native route callback. Standard minimize/maximize/restore/close controls remain in the native Windows title bar. The column row presents each visible column's custom title, active indication, profile-group marker, and compact menu. The menu exposes the designed actions for rename, URL change, external browser, expand/restore, duplicate, profile assignment, and close. Other edit panels may still temporarily use expanded shell height. Actions whose native state and backend are D2/D3 scope are visibly disabled or documented as not wired in this D1 spike; do not imply they are complete.

There is no permanent address field, side rail, or redundant navigation toolbar. Per-column history controls may be added to the header in D2 after the pinned native APIs are verified. A URL editor belongs in the column menu. Widths below the established 900 logical-pixel breakpoint use the selected native view and its selected header; returning above the breakpoint restores the configured multi-column presentation.

### D1 sizing, themes, and accessibility

- Define lightweight CSS custom-property tokens for colors/surfaces, typography, spacing, borders, radii, icons, focus, and interactive states. System theme follows Windows color preference; Light and Dark remain explicit choices. Theme changes style only the local shell.
- Keep in-app shell dimensions in CSS logical pixels and size the shell native child to the same 68 px logical height. Retain system-provided Windows controls and standard native non-client accessibility.
- All interactive shell controls have accessible names, visible focus rings, keyboard activation, and logical Tab order. Menus and in-shell panels are keyboard-dismissible and return focus to their initiating control.
- The settings popup opens near its trigger, clamps to the owning monitor's work area, closes on Escape or focus loss, and keeps commands in the privileged shell. Host verification across scaling changes, live window movement/resizing, and multiple monitors remains pending.
- Toolbar visibility is versioned in local JSON. A visible “Show controls” button remains at the top-left when hidden; `Ctrl+Shift+B` restores the full toolbar. A native WebView2 accelerator hook forwards this shortcut from site content without script injection. Restart and actual keyboard checks remain pending.
- Do not rely on color alone: active column uses both a surface/underline and accessible current state; shared/isolated profile markers have text alternatives.
- Respect normal browser text zoom and Windows display scaling; prevent horizontal overflow at narrow widths. Original website accessibility remains provided by WebView2 and the websites.
- The temporary Phase C toolbar overlap is resolved as a D1 shell issue; it was not a Phase C visual-fit pass.
- Column dividers keep a 4 px line and now expose a 24 px hit area, a visible ↔ grip, hover/active/focus feedback, and an explicit resize tooltip. Continuous updates remain in memory during dragging and the final proportion write is persisted once on pointer release. Actual host mouse-drag checks remain pending.

### D1 verification and exit gate

- Capture privacy-safe Light and Dark screenshots at wide and narrow widths; show only shell and controlled fixture content, never authenticated feeds.
- The D1 Light/Dark and wide/narrow fixture captures remain in `docs/evidence/d1/`. The current runtime check used Windows 11 at 150% display scaling.
- **PASS:** Enter/Space activation; snap-left to a half-screen window; minimize; maximize and restore; normal Alt+F4 shutdown. The native title bar remains in use.
- **PENDING:** Dragging the native window edge through the narrow breakpoint; selecting each of four entries from the narrow picker; 100% display scaling; changing the Windows theme preference while System is selected; 1280×720 and 1920×1080 logical screen checks. No display or system theme settings were changed.
- D1's native title bar and compact shell direction were accepted by the owner. The narrow toolbar overlap in the implemented shell is resolved.

## D2 — Column Management

Implement one to four independent columns with create, remove, restore, duplicate, reorder, and resize controls. Use a small Rust-owned vector of column records keyed by stable local IDs; avoid a general-purpose layout framework.

Each column stores its direct URL, display title, order, profile ID, and last selected state. Default title is derived from the URL host; users may set a local custom title. Column menus provide back, forward, reload, copy/open URL, profile assignment, and close. A column's navigation and scroll state remain independent of its siblings. Multiple Bluesky columns use the same persistent Bluesky profile; multiple Reddit columns use the same Reddit profile. Isolation remains available for other user-selected profile groups.

The native-view layer computes layout bounds from the parent client area. Four-column mode divides the content area into equal or user-adjusted relative widths; narrow mode sets non-selected views invisible and sizes the selected view to the full content region. Reorder changes slot bounds and headers without recreating WebViews. Remove closes exactly one child and releases only its native handle. Manual focus mode hides siblings temporarily and restores the exact relative widths; automatic narrow mode is a separate window-width rule.

### D2 implementation and verification

- `LayoutState` is Rust-authoritative. Each `Column` carries a stable ID, URL, custom title, relative width, profile ID and runtime WebView label; vector order is the column order, while `selected_id` records the selected column. Closed-column records support restore. Workspace persistence is D3.
- `src/native_views.rs` is the single compatibility boundary for unstable Tauri child-WebView create, lookup, bounds, visibility, focus, close, navigation, reload and external-open operations. Tauri 2.13.0's public `Webview` wrapper does not expose Wry's back/forward methods, so the boundary issues only fixed `window.history.back()` / `window.history.forward()` expressions. No page-provided value is interpolated into those expressions. Review this file and rerun child-view regressions on a Tauri/Wry upgrade.
- Continuous divider resizing keeps the visible line at 4 logical px with a 24 px pointer hit target and an obvious grip. Rust enforces a 220 logical px minimum for adjacent columns. Equal-width and double-click adjacent-equalize actions are implemented. Resize updates existing native child bounds and keeps the shell header DOM in place while the divider owns pointer capture. Actual mouse use for this revised affordance remains pending.
- Header reordering uses pointer tracking and a visible drop target. Rust changes vector order while retaining each native child label, URL, profile, and live view state. Add, duplicate, close, restore-last and profile reassignment use stable IDs and the four-view ceiling.
- Column menus temporarily expand the local shell to 320 logical px. This is required because a shell HTML popover is occluded by sibling native WebViews; the expanded shell keeps the menu above content without a frameless window or remote privilege.
- **PASS:** Build and static checks (`cargo test`, `node --check web/app.js`, `node --check web/site-probe.js`, `git diff --check`). The D2 baseline had zero tests in the application target; its four relevant Phase C tests were absent after D2 source consolidation. D3 restores/migrates those regression areas and adds workspace tests: current `cargo test` runs 10 application tests (plus the metrics binary's zero-test target).
- **PASS:** Add, close, restore, duplicate; two reorder operations; unequal 31/19/25/25 proportions; double-click equalization; focus mode and exact restoration of the 31/50/75% divider positions; shared and isolated fixture markers remained with their original columns after reorder; native content and headers aligned in the captured wide layout; back/forward changed only the selected duplicate column; scrolling that column left the other three fixture columns stationary.
- **PASS:** Controlled fixtures continued to report all four shell commands denied. No remote capability was added; `capabilities/shell.json` remains scoped to the local `shell` WebView. The shell navigation callback accepts only the app's HTTPS `tauri.localhost` origin; site navigation rejects that origin for every scheme.
- **PASS:** Automatic narrow-mode picker selection reached each of the four independent fixture columns using the native selector; each selected fixture remained bound to its stable column identity and profile group.
- **PENDING:** Live native window-border resize across the 900 logical px breakpoint (the host window was tested in narrow launch and maximized states, not continuously resized across the threshold); external rendering/navigation because host-side `Resolve-DnsName example.com` returned Access denied and `Test-NetConnection` returned false; 100% scaling and a Windows System-theme preference transition; authenticated live-site workflows remain in D4/D6 scope.
- Privacy-safe D2 captures using disposable fixture profiles are in `docs/evidence/d2/`: unequal widths, reordered columns, and individual focus mode. They contain no personal feeds or authentication data.

### D2 acceptance

- Add and close columns up to the four-column maximum; no orphan child view remains after close.
- Reorder all four columns repeatedly; titles, URLs, profile IDs, and active focus follow their column IDs.
- Resize boundaries update native WebView bounds and visibility correctly in wide and narrow modes.
- Back, forward, reload, direct HTTP(S) URL entry, and custom titles work independently per column.
- Repeated create/close/reorder/resize operations finish without deadlock, stale geometry, or unbounded process-family memory growth.

## D3 — Workspace Management

Store a versioned JSON document under Tauri's app-local-data directory. Store only workspace names, column order/URLs/titles, selected column, layout settings, and stable profile identifiers. Do not put credentials, cookies, access tokens, page contents, or browsing history into the JSON file. Keep WebView2 profile directories outside the repository and preserve them across normal application updates.

Use a small schema with an integer format version and bounded values. Validate every URL and profile reference when loading. Write updates to a temporary sibling file and replace the prior file only after a successful serialization/write; if parsing fails, preserve the invalid file for recovery and offer a default workspace rather than silently discarding it. No sync or database is introduced.

Workspace restoration creates the native views after the shell and navigation policy are initialized. Restore the prior layout, order, selected column, URLs, and profile assignments. Do not promise exact scroll/session restoration beyond the persistent WebView2 behavior that D6 verifies.

### D3 acceptance

- Create, rename, select, and delete local workspaces; restore the selected workspace after a normal app restart.
- Preserve profile assignments and shared authentication without reading or exporting profile contents.
- Reject malformed/unsupported URLs and invalid JSON values safely; a corrupt configuration does not prevent a fresh workspace from opening.
- Verify config writes are local, atomic enough to avoid partial replacement, and contain no credentials or session data.

### D3 implementation and evidence ledger

- `src/workspace.rs` owns the compact, versioned JSON schema and validation/recovery/atomic-replacement helpers. The schema contains theme, stable workspace IDs/names, ordered column IDs/titles/HTTP(S) URLs/relative widths/profile IDs, selected column, and active workspace ID. Runtime WebView labels are skipped. No auth fields, history, page contents, cookies, or tokens exist in this schema.
- Windows writes serialize to a unique sibling temporary file, flush it, then replace using pinned `windows-sys 0.61.2` `MoveFileExW(REPLACE_EXISTING | WRITE_THROUGH)`. Malformed or unsupported configuration is copied to a `workspaces.corrupt-<timestamp>.json` sibling before a safe default is installed. JSON URLs and profile references are validated; four columns/workspace and 32 workspaces maximum.
- Browser profiles remain owned by persistent WebView2 profile identifiers and the existing profile root, outside workspace records. Shared/isolated identifiers map to the existing Phase C GUIDs; a separate generic group uses a new GUID. Workspace deletion never calls profile deletion.
- Only the active workspace owns native child views. On switching, target children are created first (transient ceiling eight), then old views are closed. Inactive workspaces retain bounded JSON state only; page history and exact scroll position are not restored. Authentication remains available through its independently persistent profile.
- Theme preference is now in the same local JSON document. On first launch without configuration, the shell migrates the prior `polydeck-shell-theme` value once and then removes that key. This migration path is implemented; runtime verification remains pending.
- **PASS — automated:** 10 original D3 application unit tests were retained. The current suite has 12 application tests, adding D4 preset defaults and URL/title/profile validation. They cover URL/security regression, fixture route restriction, stable reorder, config serialization (no runtime/auth fields), invalid URL/profile/width/selection rejection, malformed-config backup, and write/load atomic replacement.
- **PASS — runtime:** created a one-column workspace, added a second column, dragged to unequal widths (saved relative widths 0.6169/0.3831), duplicated the workspace with stable fresh column IDs, switched repeatedly to the four-column workspace and back, retained shared/isolated profile associations, and restarted twice. Startup restored the previously active workspace, column selection, ordering, and 62/38 width proportions. Disposable fixture pages confirmed existing profile marker persistence without viewing authentication data.
- **PASS — lifecycle:** both normal window closes exited the verified Polydeck process; no Polydeck process remained before the next launch. Inactive views were released on workspace switch. The workspace model has no profile deletion path.
- **PASS — recovery helpers:** malformed JSON was rejected and copied byte-for-byte to a recovery sibling in unit testing; invalid schema values were rejected in tests.
- **OWNER-VERIFIED — runtime:** on 2026-12-06 the owner confirmed successful workspace deletion during manual app testing. The confirmation dialog itself remains pending because its interaction was not explicitly confirmed. A privacy-safe Personal four-column screenshot is saved at `docs/evidence/d3/workspace-personal.jpg`; a separate Reading-workspace screenshot remains pending.
- **PENDING — runtime:** malformed-config startup recovery was not separately launched. Theme migration from legacy shell storage was not separately exercised.
- **PENDING — D2 host checks:** live border resize across breakpoint, external HTTPS website rendering because host DNS/HTTPS test was denied by the agent execution environment. Exact host-side steps: from an ordinary Windows PowerShell window, run `Resolve-DnsName example.com -Type A`, then `Test-NetConnection example.com -Port 443`; if both pass, launch Polydeck with `--phase-c-test-profile-root <new-disposable-directory>` and `--phase-d-test-config-root <new-disposable-directory>`, use a column's **Change URL** menu for `https://example.com`, verify only that column changes, then close normally and verify its PID exits. Do not use the authenticated default profile.

The automated tests do not substitute for manual runtime review of workspace deletion confirmation or recovery startup. D3 screenshots and those manual checks remain pending for this review gate.

The reproducible runtime notes are in [docs/evidence/d3/TEST_EVIDENCE.md](evidence/d3/TEST_EVIDENCE.md).

## D4 — Primary Platform Workflows

All platform workflows use generic URL-based native WebViews. Polydeck+ does not call Bluesky, Reddit, or LinkedIn APIs and does not scrape or transform site content.

### Add-column workflow

- The compact local-shell **Add column** panel starts with Bluesky, Reddit, and Website choices. Each choice fills only the editable URL, title, and recommended existing profile group; it does not invoke a platform API or inject website scripts.
- Bluesky defaults to the existing shared Bluesky profile, Reddit defaults to the existing shared Reddit profile, and Website defaults to the generic profile. The profile selector may intentionally choose any of the three persistent groups.
- Rust validates external HTTP(S) URL syntax (including rejecting embedded credentials and privileged shell origins), the 1–48 character title, profile ID, and four-column limit before creating the child WebView. Platform lists, custom feeds, subreddits, and other sites use user-supplied URLs.
- The shell capability grants the preset-default and create commands only to the local shell WebView. External site WebViews remain without Tauri command capabilities.
- Agent verification covers preset defaults, the Add Column panel, input validation, and normal fixture-app shutdown. Live website workflows and authenticated session tests below remain product acceptance and are not inferred from this UI verification.

### Bluesky

- Provide easy user navigation to the main feed, existing user lists, and custom feeds through the website UI or user-provided URLs.
- Support the main feed, a list, and a custom feed in separate columns. These columns share the persistent Bluesky profile while preserving independent URL/navigation/scroll state.
- Product acceptance is manual and read-oriented. No posting, replies, likes, reposts, or other account modifications are part of the test plan.

### Reddit

- Support the authenticated personal home feed and individual community URLs in separate columns.
- Reddit columns share the persistent Reddit profile and keep navigation/scroll state independent.
- Do not vote, comment, post, react, or otherwise modify the account during validation.

### Generic sites and authentication

- Direct HTTP(S) navigation remains available for ordinary sites, with per-column profile selection and native WebView2 website behavior.
- Authentication is performed by the user on the original website. Polydeck+ does not capture credentials or inspect cookies/tokens.
- Preserve normal provider checkpoints and site restrictions; record incompatibility rather than bypassing it.

### D4 acceptance

- Manually validate Bluesky main feed, at least one existing list, and one custom feed in independent columns with a shared persistent Bluesky session.
- Manually validate Reddit home feed and at least one community in independent columns with a shared persistent Reddit session.
- For both platforms, authenticate manually if required, restart normally, and confirm sessions remain available without inspecting authentication storage.
- Confirm scrolling and navigation in one column does not alter another column's URL or scroll position.
- Verify one ordinary website login and persistence as specified by the approved product criterion. Broad ordinary-site coverage remains part of the D6 deferred test plan.

## D5 — RSS/Atom

RSS/Atom is secondary. The original detailed architecture is in [PHASE_D5_RSS_ATOM_DESIGN.md](PHASE_D5_RSS_ATOM_DESIGN.md); implementation evidence is in [D5_ACCEPTANCE_REPORT.md](evidence/d5/D5_ACCEPTANCE_REPORT.md). Owner-approved exact dependency pins are integrated through the previously validated spike crate. Essential application-level helper-backed refresh and reader/article isolation checks remain pending; RSS must not be available for ordinary use until those checks pass. Earlier package research snapshot (2026-12-06):

| Candidate | Proposed use | Review notes |
|---|---|---|
| [`feed-rs` 3.1.0](https://docs.rs/crate/feed-rs/3.1.0) | Parse Atom and RSS in one crate. | Exact pin retained; parser runs after the preflight. JSON Feed is rejected. |
| [`ureq` 3.6.0](https://docs.rs/crate/ureq/3.6.0) | Bounded HTTPS GET without a separate async runtime. | Exact pin retained with native TLS, direct-only connections, platform trust verification, destination pinning, timeouts and response bounds from the spike. |

Root `url` is exact-pinned at 2.5.9 to satisfy feed-rs 3.1.0's `url ^2.5.8` requirement; all other existing root direct pins are retained. Do not add a framework, feed database, background service, or article-body extractor.

### D5 behavior and acceptance proposal

The implementation package contains user-supplied HTTPS RSS/Atom URLs, editable titles, safe text/metadata display, manual refresh, 30-minute or Off auto-refresh, stale local cache, article opening in a separate WebView, and existing workspace/layout operations. HTML summaries are safely omitted. No images, discovery, OPML, aggregation, authenticated feeds, read/unread state, or article scraping are included. The owner conditionally accepted D5 for progression to D6, but the Add Column choice, refresh/article actions, and cached-payload delivery are gated off until essential helper, network, reader-isolation and lifecycle checks pass. RSS remains unavailable for ordinary use; see the D5 report and D6 ledger.

## D6 — Integration, Performance and Quality Assurance

D6 combines integration regression with all deferred technical and product validation. Do not repeat previously accepted Phase C evidence without a regression reason; retain its artifacts and identify the exact regression trigger when a retest is needed.

### Mandatory technical acceptance

1. **Cold startup:** Ten valid cold launches; median time from process launch to verified interactive four-view state is ≤4,000 ms. Every trial must include the verified executable/window/setup trace, process-family attribution, normal shutdown, and cleanup. Reject incomplete runs; record initialization failures separately from valid launch samples and investigate recurring setup timeouts before retrying. Existing Rust utility: `phase_c_metrics cold-start`.
2. **Idle private working set:** Four native fixture views; five-minute settling period followed by the five-minute measurement window in the corrected Rust utility. Measure the complete verified application process family with `PROCESS_MEMORY_COUNTERS_EX2.PrivateWorkingSetSize`; post-settling maximum ≤1,200,000,000 bytes. Do not substitute private bytes or total working set.
3. **Active CPU:** Four native fixture views and a representative 15-minute controlled scroll/navigation/back workload. Mean process-family CPU over the final 300 seconds ≤35%, normalized and reported per the approved utility/method. Preserve raw samples and attribution.
4. **Comparative Edge benchmark:** Compare Polydeck+ with both ordinary Edge tabs and simultaneously visible Edge windows. Follow the full [approved benchmark methodology](POC_SPECIFICATION.md#comparative-benchmark-methodology): ten cold and ten warm launches per view count, three repeat runs, one/two/four equivalent views, five-minute settled idle, 15-minute active browsing, and the approved two-hour stability run. Match hardware, URLs, viewport/DPI, authentication state, network, and duration. Report process-tree private working set, CPU, launch time, stability, and responsiveness. Separate blank shell/view baselines from loaded website costs and label estimates as estimates. No relative performance advantage is assumed.
5. **Security/profile regression:** Keep the production shell-only capability boundary. Recheck external-origin command denial, local-origin navigation denial, file/local-resource restriction, popup denial, permission denial, and shared-versus-isolated storage with disposable profiles. Never inspect real authentication cookies or tokens.
6. **Lifecycle/stability regression:** Check close/restore/reorder/resize/focus, normal shutdown and process-family cleanup. Previously passed nine-trial shutdown matrix and two-hour fixture soak remain accepted unless code changes create a regression reason.

The three local performance thresholds and full Edge comparison were transferred from Phase C by explicit owner approval. They remain **PENDING** until valid D6 measurements are reviewed. Their definitions remain unchanged. Use the existing Rust utilities and outputs; do not add another measurement system without an identified defect in those utilities.

### Deferred product and live-site validation

- Exhaustive authenticated live-site resource/performance runs for Bluesky and Reddit, reported separately from fixture and shell/runtime costs.
- Extended daily-use narrow-column sessions at 1280×720 and 1920×1080, including 100% and 150% scaling. Record completion, errors, site checkpoints, and layout-related failures.
- Bluesky custom-feed product acceptance alongside the main feed and a list in shared-session columns.
- Reddit personalized home feed and one or more communities in independent shared-session columns.
- Ordinary website authentication compatibility and persistence, with any authentication done manually by the user on the original website.
- Cross-platform browser support, Android, browser extension, and LinkedIn remain out of Phase D scope.

### D6 execution and acceptance

- Use the same Windows 11 machine, power mode, WebView2 Evergreen installation, and controlled fixtures for comparisons; record OS, display scaling, CPU/RAM/GPU, Edge version, and WebView2 version.
- For live sites, use the user's normal authenticated profile only with explicit manual interaction when needed. Do not capture personal feed screenshots or inspect/store credentials, cookies, or tokens. Do not publish, comment, vote, react, or modify accounts.
- Produce raw, privacy-safe CSV samples, machine-readable summaries, test-run metadata, and screenshots only from non-personal fixtures. Every result has `PASS`, `FAIL`, `PENDING`, or `INCONCLUSIVE` plus scope and limitations.
- All mandatory technical thresholds pass and security/lifecycle regressions pass before full Technical GO can be reported. Product validation may be reported separately; all primary product criteria must pass before Product GO.

### D6.1 owner-feedback UX package and current review

- Navigation policy uses the native WebView2 `NewWindowRequested` event to read `IsUserInitiated`, marks every request handled, and sends only credential-free HTTP(S) targets to `ShellExecuteW` when user-initiated. Same-view HTTP(S) navigation remains in its existing column; unsafe and unsolicited popups stay denied. No page script is injected. The pin adds a direct root reference to already-resolved `webview2-com = 0.39.1`; no version change is expected. Authentication implications for OAuth `target=_blank` flows require host product testing.
- Settings uses a temporary owned native window, an unprivileged local `settings-popup` WebView label, a strict local-document route, and an allowlisted `settings-action` route. Only theme and toolbar visibility actions are emitted to `shell`; website views cannot open this window or navigate into its local routes. The popup clamps its initial point to the current monitor's work area and closes on focus loss or Escape. Dynamic repositioning under live parent resize/movement and multiple-DPI monitor transitions remain pending.
- Toolbar visibility is persisted in version-3 local workspace JSON. v1/v2 configurations migrate with toolbar visible. A 36 px recovery strip exposes “Show controls,” and the native WebView2 `Ctrl+Shift+B` accelerator forwards a local event from website views. Runtime persistence and keyboard recovery are pending.
- Divider affordance changed from an 18 px target with no strong cue to a 24 px target, 4 px visible track, ↔ grip, hover/focus/active states, and a descriptive tooltip. Drag updates use non-persisting layout changes and save the final proportions on release. Actual pointer tests on every divider remain pending.
- The safe launcher builds a four-fixture config beneath `target/` and passes explicit config/profile/cache/diagnostics roots, leaving `LOCALAPPDATA` unchanged. The current release executable is `target/release/polydeck-plus.exe`. A release attempt exited during shell child-WebView creation before a targetable window appeared in this agent environment. A pre-existing debug window was left untouched. Treat application runtime, screenshots, and host interaction checks as **INCONCLUSIVE/PENDING**, not pass.
- Regression suite: `cargo test --locked --offline` passes 19 application tests (plus two zero-test utility binaries); `cargo fmt --all -- --check`, both JavaScript syntax checks, and `git diff --check` pass. `cargo build --release --locked --offline` passes and produces `target/release/polydeck-plus.exe`. The safe runtime attempt remains inconclusive before a targetable release window appeared. See the [D6.1 UX report](evidence/d6/D6_1_UX_REPORT.md). The full D6 performance benchmark has not started.

### D6.2 visual/interaction refinement

- Subtle auto-low-visibility scrollbars apply only to the shell and bundled reader; external site content remains untouched.
- Reddit layouts narrower than a provisional 520 logical px show an app-owned width tip to widen or focus the column. Native bounds/scale and screenshot evidence must be compared on a normal host before attributing clipping to Polydeck or changing default widths.
- Tokens, popup, shell, reader, app mark, favicon and window icon share a blue ramp. The ICO/RAW icon assets are included without adding a runtime dependency.
- Future enhancement approved for the backlog: Alt+mouse wheel horizontally scrolls a workspace only if a future layout introduces more than four columns or horizontal overflow. Not in current implementation scope.
- D6.2 native visual checks remain subject to the safe runtime host limitation; see the [D6.2 report](evidence/d6/D6_2_UX_REPORT.md) and acceptance ledger. Do not start the full D6 benchmark until this UX gate is reviewed.

## D7 — Final Technical and Product Acceptance

At D7, publish two separate decisions:

- **Full Technical GO:** pinned architecture operates reliably; shell/remote security boundary, shared/isolated profile behavior, authentication persistence, geometry/lifecycle, and all D6 performance thresholds and comparative benchmark evidence satisfy their approved criteria.
- **Product GO:** Bluesky main feed/lists/custom feeds, Reddit personalized home/community workflows, shared authentication, independent columns, generic site browsing/authentication, narrow daily-use usability, and any approved RSS/Atom secondary criteria meet the product acceptance tests.

Do not infer either result from the other. Phase C's Conditional Technical GO is phase sequencing permission only, not a D7 result. **Both full Technical GO and Product GO must pass before production development is approved.** Any missing or ambiguous result remains `PENDING` or `INCONCLUSIVE`; no threshold is presumed passed.

## Implementation sequence and gates

1. **Design approval gate (passed):** D1–D7 structure and D1 UI/UX direction were approved.
2. **D1 (accepted):** Compact shell, tokens, themes, responsive shell, settings popup, toolbar recovery, and local edit panels are implemented. Current settings-popup screenshots and runtime interaction remain pending; Windows scaling and live System-theme checks stay in the D6 ledger.
3. **Compatibility seam (accepted):** `native_views.rs` contains the unstable child-WebView calls and the shell-only security boundary remains in place.
4. **D2 (accepted):** Stable native columns, unequal resizing, reorder, focus/restore, and controls are implemented. The unverified live border-resize and external-rendering checks remain documented.
5. **D3 (accepted):** Versioned local JSON workspace management, bounded inactive-view lifecycle, and theme configuration are implemented. The owner's successful deletion result is recorded; the confirmation prompt and several runtime checks remain pending.
6. **D4 (owner-verified core):** Main/list/home/community workflows, reorder, profile create/switch and four simultaneous live columns are owner-verified. Bluesky custom feeds, session restart persistence and broad ordinary-site authentication remain pending in [the D4 evidence ledger](evidence/d4/TEST_EVIDENCE.md); this is not Product GO.
7. **D5 (conditionally accepted for D6):** RSS remains disabled for ordinary use until integrated helper, security and reader/article lifecycle checks pass. D6 retains these requirements; no D5 expansion or Product GO follows implicitly.
8. **D6.1 (current review gate):** Review external-link handling, compact settings, toolbar recovery, divider discoverability, targeted tests and runtime evidence in [the D6 ledger](evidence/d6/ACCEPTANCE_LEDGER.md). The full D6 performance benchmark has not started.
9. **D6:** After D6.1 review, perform mandatory metrics, comparative Edge and deferred product validation; retain raw reproducible evidence.
10. **D7:** Review full Technical GO and Product GO independently. Stop if either gate fails or remains pending.

## Technical risks and unresolved decisions

| Risk / decision | Current plan |
|---|---|
| Unstable Tauri child-WebView APIs | Contain in `native_views.rs`; pin versions; review release/API churn and regression-test before upgrades. |
| Performance thresholds have no valid result files | Carry to D6 unchanged; use existing corrected Rust utility; do not claim success before valid samples. |
| Tauri/WebView2 process attribution | Verify root executable, parent-child process family, WebView2 renderer instances, normal close, and cleanup for each measurement; report ambiguity rather than guessing. |
| Website behavior/checkpoints vary over time | Use manual workflows and record site behavior; do not spoof, scrape, or automate around provider controls. |
| Long-term WebView2 profile compatibility | Preserve profile paths and back up only as a user-controlled app-data operation; never read or export auth storage. Test app upgrade/restart behavior. |
| Toolbar overlap and final visual language | Temporary spike toolbar overlap is resolved in D1. The owner-approved restrained visual direction is implemented; screenshot and functional review remains open. |
| Workspace JSON format and recovery | Use small versioned schema and safe fallback; decide migrations and backup retention during D3. |
| Profile defaults and user control | Keep named platform groups shared by default and generic profiles explicit; review the settings language and isolated-profile affordance in D1/D3. |
| RSS/Atom dependencies and network safety | `feed-rs`/`ureq` are candidates only. D5 needs separate license/MSRV/dependency-size approval and a safe redirect/private-address policy. |
| External browser launch | Decide if needed for D2; if approved, use a shell-only allowlisted HTTP(S) action and a scoped opener capability. |
| Distribution/runtime packaging | Keep Windows-first and use installed Evergreen WebView2. Evaluate installer/portable packaging and signing only after PoC acceptance; no production distribution decision is made here. |

## Out of scope

No backend, database, synchronization service, social platform API, scraping, credential/session inspection, dedicated posting actions, Android implementation, browser extension, standalone webapp, or LinkedIn mandatory workflow. No dependency migration is planned absent demonstrated technical necessity.
