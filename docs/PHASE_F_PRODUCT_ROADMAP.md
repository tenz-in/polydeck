# Phase F — Windows Product Development Roadmap

**Status:** F1 conditionally closed for progression; F2.3 owner-accepted; F6.3 synthetic stabilization complete; F7.5 records owner approval of RC.3 and prepares local `0.1.0` artifacts; technical/product gates remain open
**Foundation:** Rust, pinned Tauri architecture, native WebView2, bundled static shell, local JSON configuration  
**Product:** Windows-first, reading-first, local-first

## Objectives and boundaries

Phase F turns the accepted PoC into a dependable Windows desktop product through seven reviewable packages. Keep the current architecture and the shell-only privileged boundary. Use measured evidence before changing performance-sensitive code.

Do not introduce a backend, database, social platform APIs, scraping, dedicated publishing features, synchronization, Android dependencies, browser-extension infrastructure, or speculative cross-platform abstractions. RSS remains disabled and deferred unless the owner explicitly reprioritizes it. Android may be considered only after Windows completion and stabilization.

## Package order

| Order | Package | Primary outcome | Exit gate |
|---:|---|---|---|
| 1 | F1 — Product foundation and reliability | Predictable startup, shutdown, profiles, workspace config, and diagnostics | Reliability criteria and original performance thresholds pass or remain explicitly owner-waived for non-release work; no unexplained process/profile conflict |
| 2 | F2 — Professional UI/UX | Compact, accessible menus and refined application controls | Owner-approved visual/interaction review; native layering, keyboard, scale and monitor checks pass |
| 3 | F4 — Extended multi-column workspace | More than four columns, overflow and horizontal navigation | Geometry, reorder, persistence, memory, CPU and lifecycle tests pass at the approved maximum |
| Deferred | F3 — Persistent Reading Position | GitHub Issue #2; semantic continuity remains the goal | Resume only after separate owner reprioritization; all existing F3 evidence remains preserved |
| 5 | F5 — Ad and tracker blocking | Local opt-in network filtering for GitHub Issue #1 | Security/privacy review, controlled runtime, site compatibility and performance gates pass; opt-in behavior and rollback reviewed |
| 6 | F6 — Feed Rewind (approved future exploration) | Explicit per-column bounded downward browsing aid | Separate technical/provider review and opt-in UX approval; no post harvesting or reading-state tracking |
| 7 | F7 — Windows distribution and release readiness | Reproducible installer/portable package and release operations | All Windows release acceptance criteria pass; Full Technical GO and Product GO assessed independently |

Full F1 acceptance remains a prerequisite for release; its original four-second cold-start criterion is unmet and all other outstanding reliability criteria remain mandatory release gates. F2.3 is owner-accepted at the product level, with individually unverified runtime rows still pending. F3 remains deferred with Issue #2 open. By explicit F7.3 owner decision, ordinary capacity is eight with a four-column default; eight-view resource, persistence, DPI and lifecycle gates remain pending and are not waived by the capacity decision. Modifier-wheel navigation is deferred for consideration near the end of Windows development and is not a dependency of F6. F5.1 feasibility and the limited F5.2A loopback cases were accepted. F5.2B matcher-only performance passed; broad compatibility, updater runtime, lifecycle, resource and advisory checks remain pending. F5 functional use is owner-accepted for the observed manual updates and Reddit browsing session; its technical, security, performance and lifecycle gates remain mandatory for F7. Blocking stays off by default. The owner added Feed Rewind as a future F6 exploration; F6.1 now recommends NO-GO for the current Tauri/Wry native input path; the former distribution/release package is renumbered F7.

## F1 — Product foundation and reliability

**Current review state:** the first website WebView2 environment/profile initialization is the dominant stage (5.50–5.74 s in two four-view traces); source review confirms compatible environment reuse can benefit later website views but cannot remove this first initialization cost. The historical cold-start median remains 8.619 s and misses the unchanged 4-second target; no safe measured correction is identified. Two fresh disposable launches reached readiness in 6.64–6.65 s, but neither captured a complete close/exit trace; no reused-profile comparison is claimed. Two earlier disposable normal-close runs observed process-family exit at 1.664/1.666 s, but the historical long-tail observation remains unresolved. The same-config/profile named-mutex guard passes Windows unit tests for collisions, case aliases, independent roots and release; the competing-process host notice test remains pending. See [F1 reliability report](evidence/f1/F1_RELIABILITY_REPORT.md).

### Work

- Add lightweight startup stage timing around workspace JSON load, Tauri window creation, shell WebView creation, each native website WebView, and first applied geometry. Keep the existing distinction between native-view-ready and page-content-ready.
- Profile the measured >4-second startup and optimize only demonstrated bottlenecks. The current source creates the shell first and initial website views sequentially; do not parallelize or redesign ownership without measurements and a targeted safety review.
- Diagnose and resolve, or accurately bound and document, natural WebView2 process-family shutdown. Preserve correct PID, creation-time, process-image/path and active-snapshot attribution. Never force-kill WebView2 children as normal shutdown.
- Define safe duplicate-instance behavior with disposable roots. Prevent conflicting access to the same persistent browser profiles; test single-instance handling or graceful refusal only if evidence justifies it.
- Verify persistent shared Bluesky/Reddit profiles remain stable across launches and failures, without inspecting or exporting credentials, cookies or tokens.
- Maintain versioned workspace JSON compatibility, safe atomic writes, corrupt-file preservation, and non-destructive migrations.
- Keep diagnostic logs lightweight, local, opt-in where they could expose browsing details, and free of URLs/query strings, tokens, cookies, or page content by default.

### Exit criteria

- Ten valid cold launches have median readiness ≤4,000 ms using the existing approved definition and disposable profiles. Existing 7/10 result remains a miss until a valid post-optimization run passes.
- Normal shutdown leaves no owned app/WebView2 family active within the approved 30-second observation window across one, two and four views, shared/isolated profiles, and normal/failure shutdown paths. Capture natural exit timing with PID+creation-time evidence; preserve roots on timeout.
- Duplicate-instance and profile-lock behavior is deterministic and tested only against disposable profiles.
- Workspace compatibility, persistence and recovery regression tests pass with existing user configuration preserved.
- Four-view idle private working set remains ≤1.2 GB; retain the already-passed 212,938,752-byte baseline as regression evidence.

F1 acceptance is not complete until startup meets the unchanged target, relevant lifecycle and profile-conflict checks are resolved, and remaining owner-dependent profile verification is recorded. See the F1.2 reliability report for its conditional progression recommendation; a transition still requires explicit owner approval.

## F2 — Professional UI/UX

### F2.1 — Representative compact column menu (accepted)

- Compare Tauri/Muda native menus, direct Win32 menus, additional owned native controls, WebView popup windows, and the expanded-shell fallback. See [F2.1 native-menu spike](evidence/f2/F2_1_NATIVE_MENU.md).
- Validate only the column overflow menu first. Use `Window::popup_menu_at` from the exact pinned Tauri release. Menu actions return through an allowlisted native event to the privileged shell only.
- Keep the existing HTML menu and shell-height expansion as a fallback. Do not migrate workspace, profile, Add Column or settings menus until the owner accepts the representative menu.
- Confirm overlay stacking, stable geometry, action handling, Escape/outside dismissal, focus return, window edges, DPI/monitor behavior, and startup/shutdown/profile regressions in the disposable fixture. Owner accepted the representative native menu; retain pending matrix rows as recorded in the ledger.

### F2.2A — Native workspace overflow and representative Edit Column modal (accepted)

- Use the already owner-accepted Tauri/Muda `popup_menu_at` native menu for the main workspace overflow actions. Keep its actions allowlisted and routed only to `shell`.
- Evaluate native Win32 dialogs against Tauri's combined `WebviewWindowBuilder`. For the initial form, use only a bundled local Edit Column document in a native owned WebviewWindow; do not use the previous visible-window-then-attach-child sequence.
- Build the window only through an async command or separate thread, as the pinned Tauri API warns of a Windows deadlock when creation is called from synchronous commands or event handlers.
- Create hidden/unfocused; wait for data, theme, control initialization and title-field focus readiness before disabling the owner and presenting the window. Center relative to the workspace HWND and clamp to the current work area.
- Keep strict local navigation, denied permissions/popups, a dedicated capability restricted to the exact dialog WebView, server-side validation, standard close, Escape, Cancel, focus return and a readiness timeout.
- At F2.2A, an expanded-shell Edit Column form was retained temporarily as a recovery fallback. F2.2C retires all such shell fallbacks. Owner confirmed the Edit Column modal renders correctly, its appearance is approved, its interaction works as expected, and the native main toolbar overflow works; that general acceptance does not pass untested DPI, repeat-open, focus, failure recovery, geometry, or shutdown checks.
- Owner-confirmed D6.2B–D6.2E blank popup and startup regressions remain an explicit caution. Combined window+WebView creation and hidden-until-ready presentation are design differences, not yet evidence of host reliability.

### F2.2B — Complete native menu and modal migration (owner review failed)

- Simple actions and selections use Tauri native Windows context menus: column commands/profile assignment, workspace selection, workspace overflow commands, and toolbar actions.
- Forms and management use bundled, owned modal WebView windows: Add Column, Manage Workspaces, Manage Profiles, Settings, and the previously accepted Edit Column form. Workspace create, rename, duplicate, select and confirmed delete are inside the workspace manager; profile create/rename is inside profile management.
- Each modal uses a unique WebView label and a capability scoped to its specific actions. A common Rust builder handles ownership, asynchronous creation, hidden-until-ready presentation, theme, local navigation, denied popups/permissions, timeout, focus return and cleanup. External website views do not receive dialog capabilities.
- Historical implementation retained expanded-shell fallbacks; owner review found they could appear alongside or instead of native UI. See F2.2C.
- Runtime verification remains required for every dialog/menu's rendering and action paths, focus/keyboard behavior, repeated opening, DPI/monitor placement, geometry stability, startup/shutdown, configuration persistence and profile isolation. F2.2A owner acceptance does not imply these individual checks passed.

### F2.2C — Legacy UI retirement and native interface stabilization (source correction complete; runtime pending)

- Remove all expanded-shell panels/forms/column menus, fallback callbacks, associated styles/state/commands/permissions, and shell-height expansion logic.
- Keep native context menus for simple selection/actions and existing owned local dialogs for forms. A failed invocation produces a compact notice and allowlisted, privacy-safe diagnostic; it never opens alternate UI.
- Preserve fixed shell and website geometry. No menu/modal open/close path changes WebView bounds.
- The exact Tauri/Windows native workspace-menu failure stage from `7798904` is inconclusive because that build swallowed errors. The regression evidence and source findings are recorded in [F2.2C report](evidence/d6/F2_2C_LEGACY_UI_RETIREMENT.md).
- Release build and static regression tests are required; actual Windows menu/modal rendering, actions, focus, repeat behavior, geometry, startup, shutdown, profiles and security remain host runtime acceptance items. Stop at the F2.2C owner review gate.
- The earlier follow-up attempted to clear stale shell UI before opening native surfaces but failed owner review. F2.2C removes the legacy UI and fallback paths instead; no cleanup shim or alternate UI remains. The source-level correction and remaining runtime checks are documented in the F2.2C report.

### F2.3 — Final UI/UX refinement (owner accepted; individual runtime criteria pending)

- Keep the approved compact shell, blue palette, native context menus, owned local modal architecture, native title bar and stable website geometry. Do not redesign.
- Align the Add Column form sequence so Website URL appears directly above its input. Keep all fields labelled and inputs associated.
- Standardize the five owned dialogs on the Edit Column typography, spacing, field, focus, action and error styles. Dialog initial sizes are content-appropriate and scroll at higher text scale; host confirmation remains required.
- Keep profile choices as normal keyboard-operable buttons with announced selection state. Escape cancels the nested workspace-delete confirmation before closing the full dialog and returns focus to its trigger.
- Preserve compact 68 px shell chrome, current icon/control hierarchy, tooltips, visible state feedback, Light/Dark/System tokens, OS-native menu appearance, and no permanent sidebars/address fields.
- A disposable Windows launch was attempted with isolated config, profile, cache and diagnostics roots, but no targetable Polydeck window appeared and no native-ready marker was recorded. Runtime rows and privacy-safe dialog screenshots remain pending; no personal-site window was manipulated.
- The owner accepted F2.3 at the product-owner level, including refined dialogs, native menus, and column create/delete/reorder behavior. Preserve unverified runtime rows as pending. See [F2.3 refinement report](evidence/d6/F2_3_UI_UX_REFINEMENT.md) and [acceptance ledger](evidence/d6/ACCEPTANCE_LEDGER.md).
- Do not inject CSS/scripts into websites or reintroduce global FluentOverlay configuration. RSS remains disabled.

### Work

- Keep the current application identity, workspace selector, add-column action, layout controls and settings compact. Refine column headers and frequently used controls without adding permanent address fields or sidebars.
- Keep the restrained blue design-token system, Light/Dark/System themes, native Windows title bar, contrast and accessibility behavior consistent.
- Revisit external website scrollbar appearance only through documented, stable WebView2 host support. Do not inject CSS or JavaScript into third-party sites or rely on unsupported runtime flags.
- Test menu anchors, focus return, keyboard operation, Escape/outside dismissal, 100% and 125% display scaling, window movement, resizing and multiple monitors.

### Exit criteria

- All shell menus are fully visible above native website views, usable, keyboard-accessible and do not expand the permanent workspace height.
- Toolbar visibility always has a visible recovery path and documented shortcut; preference persists and is recoverable after restart.
- Divider dragging remains discoverable and reliable; owner-approved unequal-width resizing, layout persistence, focus mode, blue palette and external-link behavior do not regress.
- Any scrollbar refinement is separately marked PASS only on surfaces Polydeck+ controls. External site scrollbars remain unchanged unless a safe native mechanism is verified.

## F3 — Persistent Reading Position (deferred; GitHub Issue #2 remains open)

**Current status:** Deferred by owner on 2026-12-07 to prioritize core Windows product functionality. This is not a rejection or completion. Preserve the F3.1 reports, prototypes and experimental evidence; do not perform additional F3 research until reprioritized. Native WebView state retention and close-to-tray are also deferred.

### F3.1 — Feasibility finding

- The owner clarified that the product requirement is semantic continuity: resume at the same post/reading boundary after new posts appear above it. Exact pixel location is secondary. Automatic return to latest content must not interrupt reading; latest/top remains an explicit action.
- Pinned Tauri 2.13.0 and Wry 0.58.2 expose WebView navigation and script-evaluation APIs, but no native scroll-position/session serialization API. WebView2 profile persistence concerns browser data; it does not document scroll/session restore across destroyed views or app restart. Browser history may restore scroll during history traversal as user-agent behavior, not as Polydeck-managed durable position.
- Windows UI Automation `ScrollPattern` documents normalized geometric percentages and set-position, but has no associated scroll event. WebView2 exposes an accessibility projection, yet actual child-WebView scroll-container availability and stability are untested. Percentages cannot preserve post identity through inserted, deleted, reordered, or virtualized feed items.
- The owner has now authorized a narrow F3.1B research exception to inspect only the minimum DOM needed to identify one visible item's stable key/permalink and relative geometry in a local fixture, through a host-controlled isolated JS context. This does not authorize live account testing, production integration, DOM text extraction, page hooks, or broader scraping.
- F3.1C's agent-side Edge/Chrome launch failures remain historical evidence; the owner later passed all 11 synthetic Chromium cases. F3.1D's standalone Tauri/WebView2 test passed semantic restoration on a bundled fixture. In F3.1E, the WebView main frame did not pass the reviewed Bluesky origin/route check, so no post DOM was inspected. Reddit was not probed because its User Agreement prohibits the planned page-data collection without prior written consent. An authenticated disposable Bluesky Following-feed procedure is proposed but not implemented or approved. See [F3.1C](evidence/f3/F3_1C_SEMANTIC_ANCHOR_RUNTIME_POC.md), [F3.1D](evidence/f3/F3_1D_WEBVIEW2_VERIFICATION.md), and [F3.1E report](evidence/f3/F3_1E_LIVE_SITE_FEASIBILITY.md). F3.2 remains unauthorized.

### Work

- Define per-column position semantics for generic website columns and navigation history: when a position is captured, when it is restored, and how redirects or same-document navigation are handled.
- Persist only the minimum local metadata needed, keyed by stable column and navigation identity. Integrate workspace switching and restart without storing page contents or authentication data.
- Evaluate native/documented WebView2 capabilities first. Preserve the no-injection/no-scraping boundary for third-party websites. If accurate position capture requires page script injection or is incompatible with a site's application navigation, stop and seek separate owner review or explicitly narrow supported behavior.
- Core acceptance for dynamic feeds is the same previously encountered post/reading boundary after new content is inserted above it. Pixel-only restoration is a static-site fallback, not a substitute. Keep an explicit latest/top action; never automatically move the reading boundary to newest content.
- Debounce writes and use the existing versioned atomic JSON configuration path; avoid a database.

### Exit criteria

- Verified per-column position behavior across navigation, restart and workspace switching on controlled fixtures and approved representative sites.
- No cross-column, cross-profile, or cross-workspace position leakage.
- No loss of workspace configuration on malformed state, migration or rapid navigation.
- Clear documented behavior for unsupported sites and redirects.

## F4 — Extended multi-column workspace (F4.2B functional review gate)

**Historical F4 status:** F4.2B implemented four-column ordinary capacity with eight-column isolated evaluation. The owner now approves eight columns for ordinary personal use in F7.3. RC.2 raises the authoritative limit to eight; its integrated runtime review and the existing full-release resource, lifecycle, persistence and DPI gates remain pending. See the [F7.3 refinement report](evidence/f7/F7_3_RC2_OWNER_REFINEMENTS.md) and [F4 ledger](evidence/f4/ACCEPTANCE_LEDGER.md).

**F7.4 profile baseline:** New configurations use one protected persistent Default profile, and site presets no longer select profiles by platform. Existing profile IDs, WebView2 identity mappings, names where catalog metadata exists, and workspace assignments are preserved. Runtime legacy migration is covered by a disposable review launcher; cross-site session sharing and authenticated restart persistence remain owner acceptance items. See [F7.4 profile report](evidence/f7/F7_4_NEUTRAL_BROWSER_PROFILES.md).

### F4.1 — Architecture and resource budget (review package complete)

- Existing Rust-authoritative geometry supports relative widths, selection, focus, and the 900-logical-pixel narrow transition. F4.2B now adds a horizontal virtual extent and stable-column viewport anchor. Column capacity remains four in production runtime and schema validation.
- Pinned Wry uses native child windows. A three-view local fixture confirmed native clipping at the outer left/right client edges and independent vertical scrolling. Host bounds must avoid overlap; CSS clipping cannot clip these native child surfaces.
- The isolated F4.2A prototype used a Rust-owned horizontal offset and common rounded native geometry edges. Four and eight fixture views rendered and updated native bounds under aligned shell headers. Scroll and selection routes are distinct. Production code and schema remain unchanged.
- Eight was the F4.2A evaluation ceiling, not an accepted product limit. Early family private-working-set samples are exploratory, not settled idle measurements; CPU deltas were unavailable. Alt+wheel remains pending because the pinned Tauri/Wry stack does not expose the documented WebView2 host input-processing option.
- Direct release launch and one later debug launcher attempt did not expose a window or metrics; earlier interactive debug sessions did. This remains a launch reproducibility issue, not proof of a WebView geometry failure.
- The F4.2B release trace reached initial geometry and all eight local fixture content-ready markers, but the UI bridge did not expose a Polydeck window. Native visual alignment/drag and full process-family lifecycle are not verified. No settled resource conclusion is drawn.

### Work

- The F7.3 owner decision sets the ordinary per-workspace hard cap to eight. This product choice does not pass or waive settled resource/CPU comparison, Edge comparison, input/resize/DPI validation, persistent layout behavior or bounded shutdown evidence.
- Add horizontal workspace overflow and keep the future `Alt` + mouse-wheel interaction pending until a safe, supported host route is demonstrated.
- Preserve individual relative widths, reordering identity, independent navigation, profile assignment, focus mode, selected-column state and automatic narrow mode.
- Use a bounded active/inactive WebView lifecycle. Avoid retaining an unbounded number of live WebViews.

### Exit criteria

- The owner-approved maximum column count is eight. Geometry, focus, input, reorder, resize, narrow-layout and workspace persistence must be validated at that maximum; their pending release status is retained.
- Resource use remains within thresholds defined by the release criteria at the approved maximum; no extrapolation from four columns alone.
- Shutdown and profile cleanup remain bounded after switching and closing large workspaces.

## F5 — Ad and tracker blocking (GitHub Issue #1)

**Current status:** F5.1 feasibility and the controlled F5.2A WebView2 loopback cases remain accepted. The owner approved a narrowly scoped CSS-only exception in F5.2C and the production integration remains behind the existing Block Ads setting, off by default. In F5.3, the owner reports no Reddit advertisements during their production-executable browsing session; this is accepted as functional evidence for that observation only. Bluesky ad testing is excluded. F5.3 also fixes the isolated review-launcher manifest contract and implements an optional 24-hour process-local updater with existing bounded transport, atomic activation, last-known-good and bundled fallback behavior. The source/test correction is complete, but script-launched runtime and live updates are pending. Overall F5 technical acceptance remains pending. See [F5.3 final acceptance](evidence/f5/F5_3_FINAL_ADBLOCK_ACCEPTANCE.md), [F5.2D evidence](evidence/f5/F5_2D_SECURE_COSMETIC_INTEGRATION.md), [F5.2C evidence](evidence/f5/F5_2C_COSMETIC_FEASIBILITY.md), [F5.2B evidence](evidence/f5/F5_2B_COMPATIBILITY_AND_UPDATES.md), and [F5.2A evidence](evidence/f5/F5_2A_PRODUCTION_ADBLOCK_INTEGRATION.md).

### Work

- Preserve the owner's positive Reddit observation without extrapolating it to general effectiveness. On a permitted Windows host, verify the corrected disposable launcher and, where approved, CSS-disabled/enabled behavior using fresh disposable roots. Keep blocking off by default and preserve global/per-column policy and exact-origin exceptions.
- Audit each supported WebView2 resource type and first-party/source context. Preserve fail-open behavior for unknown types/context and the fixed empty blocking response.
- Keep pinned list snapshots separate from application code, with provenance, attribution, checksum validation, bounded HTTPS updates, atomic activation, last-known-good rollback, and bundled fallback. Automatic checks are opt-in, process-local, at most once per 24 hours, and use no background service.
- Measure matcher and COM callback latency, startup, memory, idle/active CPU, and lifecycle with filtering on and off, including four and eight instantiated WebViews where feasible.
- Run permitted live updater, status, Settings persistence/recovery, CSP and navigation-race checks; complete a fresh advisory audit and WebView2 callback/multiview performance and lifecycle measurements before full F5 technical acceptance. CSS selector grammar is conservatively restricted but not host-validated by a dedicated CSS parser; retain this deviation unless separately reviewed.

### Exit criteria

- Owner functional acceptance for the observed Reddit session and the earlier F5.2A loopback behavior are recorded; this is not a universal effectiveness claim. Technical acceptance additionally requires the outstanding runtime, performance, security and advisory gates to pass.
- Security review covers URL matching, redirects, resource types, source context, local-file handling, list integrity and privacy.
- Performance and compatibility remain within approved limits; false positives are recoverable.

## F6 — Feed Rewind (F6.3 synthetic stabilization complete; combined owner review pending)

The owner approved Feed Rewind as a future product package. This package is separate from GitHub Issue #2 and must not be conflated with persistent semantic reading-position restoration.

### Product concept

- Provide an explicit per-column trigger, with four selectable intensities: Soft, Medium, Strong and Extreme.
- Use a bounded rapid downward-scroll action to let the website reveal older feed content when its own dynamic loading permits it.
- Keep a clear cancel/stop action and prefer native user-input mechanisms.
- Do not identify posts, inspect/extract feed content, store reading state, or claim exact recovery to a historic post. Do not add read/unread tracking.
- Conduct a separate technical and security review before implementation. The F6.1B proposal uses only a fixed, bounded root-document scroll function; it is synthetic-fixture-only until external-page execution is explicitly approved. No scraping, APIs, persistent scripts, arbitrary code, or security bypasses.

**F6.1 result:** NO-GO for the tested native CompositionController input path; the Wry windowed controller did not expose `ICoreWebView2CompositionController`, and no input was sent. **F6.1B result:** the separate isolated Windows harness demonstrated bounded root-document `window.scrollBy()` calls in four native synthetic views, dynamic fixture loading, end-of-content behavior, and cancellation on explicit cancel, same-URL reload, and target close. The recommendation is **CONDITIONAL GO for a separate security review and owner decision only**. The fixed function is not approved for external pages; no production code/dependencies changed and F6.2 remains unauthorized. Nested scrollers, focus assertion, active-operation shutdown, process-family attribution, and CPU/memory profiles remain pending or unsupported as detailed in the [F6.1B report](evidence/f6/F6_1B_DOCUMENT_SCROLLING_FEASIBILITY.md). Modifier-wheel navigation remains separate and unimplemented. See also the [F6.1 report](evidence/f6/F6_1_FEED_REWIND_FEASIBILITY.md), [historical F6.1 trace](evidence/f6/F6_1_RUNTIME_TRACE.jsonl), and [F6.1B trace](evidence/f6/F6_1B_RUNTIME_TRACE.txt).

**F6.2A/F6.2B update:** the owner reports that isolated-world scrolling works wonderfully; an agent-run WebView2 synthetic fixture independently verified global isolation, shared DOM, no invocation of the page-patched function, and successful bounded requests. The one controller-wide single-flight callback gate retains a request until actual completion, blocks retries after timeout, and fails closed if the callback never arrives. Nine existing fault/state tests plus a cross-target gate regression test cover this policy; controller-destruction recovery and shutdown during a real unresolved COM request remain pending. The overlay prototype's custom layered-child creation path was unreliable, so the isolated spike now uses an owned non-activating layered top-level popup. Synthetic runtime confirmed target-only display over WebView2, native Cancel and hide, neighboring-column scrolling, bounded completion/hide, and 150% scale. Resize/horizontal movement while active, exact focus restoration, mixed-monitor clipping, reduced-motion/animation behavior and process cleanup remain pending. The screenshot was inspected but is not archived; sanitized numeric evidence is in [F6.2B runtime trace](evidence/f6/F6_2B_RUNTIME_TRACE.txt). Continue with practical bounded steps; do not start a broad new feasibility cycle. At that feasibility gate, no external website or production code was used; the status was superseded by the authorized F6.2C integration. See [F6.2A report](evidence/f6/F6_2A_SECURE_REWIND_INTEGRATION.md), [F6.2B report](evidence/f6/F6_2B_CALLBACK_AND_OVERLAY_FEASIBILITY.md), [callback probe](../spikes/f6_2a_isolated_world_probe/README.md), and [overlay probe](../spikes/f6_2b_overlay_probe/README.md). Blur remains omitted. F3 is deferred; F7 criteria remain mandatory.

**F6.2B functional stabilization update (2026-12-08):** the non-moving operation was traced to main-world `window.scrollBy` interception by the hostile synthetic fixture plus dispatch-only success accounting. A Tauri menu-event registration mismatch also prevented menu commands from reaching the operation, and selecting an off-screen target could leave a stale overlay rectangle. These have focused fixes. Agent Windows release runtime demonstrates actual isolated-world movement, target reveal/alignment, animated clock, and cancellation through both the overlay button and native menu, followed by normal close. This is synthetic-only evidence; no external site was opened and production Rewind remains unauthorized. Focus, active geometry changes, monitor/DPI edges, reduced motion and process-family criteria remain pending. See [F6.2B functional stabilization](evidence/f6/F6_2B_FUNCTIONAL_STABILIZATION.md).

**F6.2C integration update (2026-12-08):** Feed Rewind is now wired into the production native column menu and application command path. The fixed, bounded scroll function remains isolated from the website main world; only the specific start/cancel commands are granted to the privileged shell. The controller-wide callback lease remains held until the native callback actually completes. A Windows release run against two fresh local fixtures exercised all four intensities, target-only overlay rendering, actual scrolling, overlay-button cancellation, neighboring-column interaction, overlay cleanup and normal application exit. A fixture-only `overflow:hidden` issue was corrected after the first zero-movement run; the successful retry demonstrated actual movement. The owner-reported F6.2B prototype acceptance is recorded separately. Combined integration is awaiting owner review. Public Bluesky/Reddit tests, non-button cancellation modes, DPI/monitor-edge and active geometry changes, GIF/reduced-motion verification, pending callback shutdown and process-family cleanup remain pending. See [F6.2C integration report](evidence/f6/F6_2C_PRODUCTION_INTEGRATION.md) and [sanitized trace](evidence/f6/F6_2C_RUNTIME_TRACE.txt). This does not establish Full Technical GO or Product GO; F7 criteria remain mandatory. F3 remains deferred.

**F6.3 practical stabilization (2026-12-08):** bounded waits now check cancellation/generation frequently; partial end movement receives one bounded dynamic-load wait and at most two zero-progress probes; root scrolling that never moves reports that nested scrollers are unsupported. The call ceiling is 64 for 60 requested viewport steps plus bounded boundary probes; the operation remains capped at 35 seconds. The GIF timer follows its 30 ms average frame interval. Release-mode synthetic Windows runs exercised Soft, Medium, Strong and Extreme, including dynamic content past the prior static boundary, end-of-content, native Cancel, and a nested-only fixture. The target-only overlay disappeared after each terminal result; normal application-window exit returned code 0. The agent's owned-dialog input limitation prevented loading any public test site, so Reddit, Bluesky, news, and generic live-site compatibility remain PENDING. Owner review of the combined build, isolated Cancel latency, focus/geometry transitions, Escape/navigation/workspace/shutdown races, mixed-DPI/monitor placement, 64-call/35-second exhaustion, missing-callback recovery and process-family cleanup also remain PENDING. Live screenshots were inspected but not exported; no owner acceptance, Full Technical GO, Product GO, or F7 start is claimed. See [F6.3 report](evidence/f6/F6_3_PRACTICAL_ACCEPTANCE.md) and [sanitized runtime trace](evidence/f6/F6_3_RUNTIME_TRACE.txt). F3 remains deferred; F7 criteria remain mandatory.

## F7 — Windows final refinements and release readiness

### F7.1 — Final Windows refinements and modifier-wheel navigation

**Status:** Ready for owner review; owner review pending.
**Baseline:** `08464d7`.

- Review the existing horizontal navigation path and retain the Rust-authoritative offset, scrollbar, and Previous/Next controls.
- Reassess Alt+wheel against documented native WebView2 and pinned Tauri/Wry input APIs. Do not use global hooks, private Chromium HWND traversal, framework forks, or external-page scripts. If no supported route is available, record it as a desirable deferred enhancement.
- Ordinary capacity is eight by explicit F7.3 owner decision, with a four-column default and a hard cap of eight. This product capacity decision does not waive the outstanding eight-view geometry, persistence, DPI, lifecycle, CPU, resource and comparative-workload release criteria.
- Use isolated synthetic roots for capacity validation. Keep release thresholds and owner/product criteria unchanged.
- Perform a bounded visual/interaction coherence review without redesigning the existing menus, dialogs, themes or controls.

See the [F7.1 Windows refinements report](evidence/f7/F7_1_WINDOWS_REFINEMENTS.md) for its decision and evidence. The exploratory eight-view idle sample and automated regression suites are complete. The four-view shutdown trace remains inconclusive; owner review is still required to close that package. F7.2 packaging work has begun, but it does not waive F7.1 or release acceptance.

### F7.2 — Windows distribution and release readiness

#### Work

- Evaluate installer and portable distributions, including WebView2 Evergreen runtime prerequisite/bootstrap behavior and profile/config location.
- Produce reproducible release packaging with correct Apache-2.0 notices, application metadata, icon/branding, versioning and clean upgrade/uninstall behavior.
- Propose update channels and rollback strategy; no updater or signing service is assumed until separately approved.
- Run dependency/advisory review, security regression suite, release performance matrix, stability, profile migration and product acceptance.
- Produce support notes that describe local profile/config backup without copying credentials or session data into the repository.

#### Exit criteria

- Installer and portable option are compared and the owner selects the supported format(s).
- New install, upgrade, rollback and uninstall are validated without deleting or overwriting browser profiles or user workspace data unexpectedly.
- All [Windows release acceptance criteria](WINDOWS_RELEASE_ACCEPTANCE_CRITERIA.md) pass. Full Technical GO and Product GO are evaluated separately and both must pass before production release.

**F7.2 current state:** An unsigned `0.1.0-rc.1` direct executable and license-notice archive are prepared for disposable owner review. NSIS is configured for per-user installation with the WebView2 bootstrapper, but the installer could not be built because the Tauri CLI was unavailable and the execution environment could not resolve crates.io. No public release or tag was created. The original startup target remains unmet and all open Technical/Product gates are retained. See the [F7.2 RC report](evidence/f7/F7_2_WINDOWS_RELEASE_CANDIDATE.md) and [acceptance ledger](evidence/f4/ACCEPTANCE_LEDGER.md).

### F7.5 — Windows final acceptance and release preparation

- The owner explicitly approved RC.3 after successful Windows use. Record functional owner acceptance at the feature-set level; do not turn untested criteria into passes.
- Freeze Windows features for the initial release. Do not reopen deferred F3 reading position, Alt+wheel, profile deletion, nested Rewind, RSS, or startup optimization.
- Prepare local version `0.1.0` Windows x64 executable and portable ZIP with SHA-256, release notes and data/backup guidance. Attempt official Tauri CLI and NSIS tooling installation using supported channels.
- Only validate NSIS install, upgrade and uninstall in an isolated Windows installation environment. If no such environment or installer is available, leave the installer path explicitly pending and retain direct-run ZIP distribution.
- Preserve the original acceptance criteria and independent Technical GO / Product GO rules. The historical cold-start threshold remains unmet; open security, shutdown, process, performance, dependency and product criteria remain as listed in the ledger.
- Do not publish a public GitHub release or stable tag without a separate owner authorization.
- Document Android architecture reuse only; Phase G implementation remains unstarted and emulator-first device validation is planned before any physical-device test.

See [F7.5 Windows final acceptance](evidence/f7/F7_5_WINDOWS_FINAL_ACCEPTANCE.md) and [Android development handoff](ANDROID_DEVELOPMENT_HANDOFF.md).

## Deferred and out-of-scope work

- RSS/Atom: disabled for ordinary use; do not expand or re-enable without owner reprioritization and completion of its security/lifecycle gates.
- Android: subsequent phase after Windows completion.
- Chromium browser extension: optional long-term exploration.
- Standalone webapp: no plan.
- LinkedIn: optional; not a mandatory acceptance target.
- Dedicated posting, commenting, reactions, cross-posting, API integrations, scraping, backend, synchronization, and ad-blocking work beyond separately approved F5 are out of scope.

## Phase F governance

Each package requires a small design/review checkpoint before implementation. Preserve a traceable acceptance ledger. Do not remove or silently relax original Phase C/D6 thresholds. Any change to a threshold, security boundary, supported site behavior or package order requires owner approval and must retain the original value and reason in the ledger.
