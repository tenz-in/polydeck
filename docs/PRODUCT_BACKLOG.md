# Polydeck+ Prioritized Product Backlog

**Status:** F7.5: RC.3 functionally owner-accepted; local `0.1.0` Windows artifacts prepared; Technical GO and Product GO remain open
**Principles:** Desktop-first, reading-first, local-first, minimal dependencies, native website rendering, no unnecessary recreation of social features.

| Priority | Item | Phase/package | Status | Completion signal |
|---:|---|---|---|---|
| P0 | Startup profiling and reduction to the existing ≤4-second cold-start median target | F1 | Open; observed 7-sample median 8,619 ms | Ten valid disposable-profile launches meet the original target and provide stage timing. |
| P0 | Natural WebView2 process-family shutdown and profile-lock reliability | F1 | Open; long-tail exit unresolved | One/two/four view and shared/isolated profile close paths satisfy the existing observation bound or have an owner-approved documented limitation before release. |
| P0 | Duplicate-instance and same-profile conflict handling | F1 | Open; no conflict demonstrated | Disposable concurrent-instance tests prove safe behavior; add single-instance handling only if justified. |
| P0 | Persistent Bluesky/Reddit profiles and workspace JSON compatibility | F1 | Partly owner-verified; restart persistence pending | Owner confirms sessions after restart; migrations and recovery preserve local configuration/profile data. |
| P0 | Minimal privacy-safe diagnostics | F1 | Proposed | Local timing/process diagnostics omit browsing data and support cleanup investigation without secret capture. |
| P1 | Compact, correctly layered shell menus | F2 | Owner-approved need; current expanded-shell limitation accepted | All menus render above sibling WebViews, anchor correctly, support keyboard/focus/Escape, and preserve shell-only privileges. |
| P1 | Refined toolbar and column controls, scale/theme/accessibility validation | F2 | Partly implemented; runtime checks pending | Owner accepts consistent blue design across Light/Dark/System and 100%/125% scaling; recovery and keyboard paths work. |
| P1 | Safe native overlay scrollbar feasibility | F2 | Deferred | Implement only if a documented host-level mechanism is stable, accessible, and does not alter external site content; otherwise retain current behavior. |
| P2 | Persistent Reading Position — GitHub Issue #2 | F3 | Backlog; not implemented | Per-column reading position behaves reliably across navigation, restart and workspace switch without violating security/site boundaries. |
| P3 | Extended workspace up to eight columns and horizontal workspace overflow | F4 / F7.3 | Owner authorizes eight-column ordinary capacity; RC.3 profile-baseline candidate preserves it; full technical gates pending | Eight columns add, duplicate, delete, reorder, resize, navigate and restore in normal mode; preserve individual WebView state; complete applicable release resource, lifecycle, persistence and DPI gates. |
| P3.1 | Alt+mouse-wheel horizontal workspace navigation | F4 / F7.1 feasibility review | Deferred as a desirable enhancement; no supported per-WebView host-input option is exposed by pinned Tauri/Wry | Reassess only if a supported native route is available and preserves normal vertical scrolling, pointer capture, resize interaction and accessibility. Do not add global hooks, private HWND traversal, framework patches or website scripts. This deferral does not waive F4 technical acceptance. Ctrl+wheel remains browser zoom. |
| P4 | Ad and tracker blocking — GitHub Issue #1 | F5 | Owner functional acceptance recorded; technical, security, performance and lifecycle gates remain open for F7 | Preserve default-off settings, exceptions, manual/optional automatic list updates, last-known-good and bundled fallback. Complete F7 release checks without claiming universal effectiveness. |
| P5 | Feed Rewind: explicit per-column bounded downward-scroll action with four intensities | F6 | Integrated on review builds; synthetic evidence and some owner observations recorded; remaining runtime lifecycle/site checks open | Preserve one-column explicit bounded scrolling, native Cancel and no content extraction/history; complete F7 checks and owner review. |
| P6 | Installer/portable packaging, metadata and update strategy | F7.2–F7.5 | Local `0.1.0` direct EXE and license-notice archive prepared; installer attempt/isolated install validation recorded in F7.5 | Validate data-preserving install/upgrade/rollback/uninstall on an isolated supported host before any installer release; decide update channel separately. |
| P7 | Full Windows release acceptance and independent GO decisions | F7.2–F7.5 | Not achieved; owner accepts RC.3 functionality | All mandatory Technical GO and Product GO criteria pass independently. No missed or pending threshold is waived by owner functional acceptance or local package preparation. |
| P7.1 | Platform-neutral persistent browser profile catalog | F7.4 | RC.3 baseline implemented; fresh and legacy disposable Windows runtime checks pass | Fresh config has one protected Default profile; any website can use any profile; stable IDs/storage/workspace assignments are retained. Owner review and live cross-site/session checks remain pending. |

## Core product acceptance still required

- Bluesky main feed, lists and custom feeds in independent columns sharing the intended persistent Bluesky session.
- Reddit personalized home feed and individual subreddits in independent columns sharing the intended persistent Reddit session.
- Owner verifies Bluesky and Reddit authentication persists across normal application restarts.
- Owner verifies ordinary website authentication persistence where available.
- Multiple independent columns, unequal layout, reordering, focus mode, workspace restoration, narrow use, navigation and scrolling remain usable without dedicated APIs or scraping.

## Deferred / not in current backlog scope

- RSS/Atom: secondary, unavailable in ordinary use, and deferred; no implementation work is scheduled by this package.
- Android: subsequent development phase after Windows completion and stabilization.
- Chromium browser extension: optional long-term exploration only.
- Standalone webapp: no planned development.
- LinkedIn: optional compatibility exploration, not a mandatory target.
- Dedicated posting, commenting, reactions and cross-posting: not approved.
- Backend, social platform APIs, scraping, synchronization and speculative cross-platform abstractions: not approved.

## Owner-approved deferrals for initial Windows use

- Persistent semantic reading position (F3), Alt/Ctrl+wheel horizontal navigation, browser-profile deletion, nested-container Feed Rewind, RSS/Atom, and further startup optimization are deferred. Keep the work visible in the backlog and do not reopen it as part of F7.5.
- The Windows feature set is frozen for initial release preparation. Any new feature requires separate scope approval after this package.
