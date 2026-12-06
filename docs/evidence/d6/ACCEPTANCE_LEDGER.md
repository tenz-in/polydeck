# D6 Acceptance Ledger

**Updated:** 2026-12-06  
**Status:** D6 not started; requirements retained for the approved D6 phase. No item is passed by D5 code tests unless stated.

| ID | Acceptance criterion | Status | Evidence / notes |
|---|---|---|---|
| D6-TECH-01 | Cold-start median ≤4,000 ms across ten valid launches | PENDING | Phase C result files were missing/invalid; existing Rust utility retained. |
| D6-TECH-02 | Four-view idle private working set ≤1.2 GB after five-minute settling | PENDING | Use process-family private working set, not private bytes or total working set. |
| D6-TECH-03 | Representative active CPU mean ≤35% during final five minutes of 15-minute run | PENDING | Four native fixture views; preserve raw attribution evidence. |
| D6-TECH-04 | Full Edge comparison: ordinary tabs and simultaneously visible windows | PENDING | Equivalent sites, authentication, duration, hardware, and rendering workload. |
| D6-TECH-05 | Fresh advisory audit against current advisory database | PENDING | D5.1C local cached DB was stale. Include production root lockfile and packaged dependencies. |
| D6-TECH-06 | Packaged build launches the self-hosted DNS helper and reaps it within approved deadline | PENDING | Release executable protocol smoke with `localhost` passed during D5; installer/package lifecycle not tested. |
| D6-TECH-07 | Integrated refresh: helper-backed DNS, pinned connector, parser, bounded cache and stale fallback | PENDING | Controlled HTTPS spike tests pass. Native application refresh path still needs isolated end-to-end runtime proof. |
| D6-TECH-08 | Reader/article route isolation, DTO generation guard, Back restore, permissions/popups, and profile cleanup after WebView2 lock release | PENDING | Source and route unit tests exist; native reader/article round trip and cleanup remain unverified. |
| D6-TECH-09 | RSS memory/CPU contribution and extra article WebView profile cost | PENDING | Measure one/two/four RSS views and lazy article surfaces with bounded controlled feeds. |
| D6-PRODUCT-01 | Bluesky main feed, lists and custom feeds accepted in independent shared-session columns | PENDING | Owner-verified main feed and list pass. Custom feeds and restart session persistence remain pending. |
| D6-PRODUCT-02 | Reddit personalised home and communities accepted in independent shared-session columns | PENDING | Owner-verified home and subreddit pass. Restart persistence remains pending; no account modifications. |
| D6-PRODUCT-03 | Broad ordinary-site authentication compatibility and persistence | PENDING | Use safe fixture/account and manual sign-in if necessary. |
| D6-PRODUCT-04 | RSS usability, refresh defaults, plain-text summary behavior and narrow-column daily use | PENDING | HTML summary conversion is excluded; review whether explicit omission is adequate. |
| D6-PRODUCT-05 | LinkedIn mandatory compatibility | NOT REQUIRED | LinkedIn remains optional exploration. |
| D6-GATE | Full Technical GO and Product GO assessed independently | PENDING | Both gates must pass before production development; D4 live product acceptance remains pending. |
| D6.1-UX-01 | User-initiated HTTPS target=_blank opens in default browser; same-tab navigation remains in current column; unsafe/unprompted popups denied | PENDING | Source policy and safe-target unit tests pass. Actual WebView2 event ordering, click gesture, ordinary site navigation and authentication workflow need host runtime validation. |
| D6.1-UX-02 | Compact settings popup anchored near trigger; focus, Escape, DPI, movement, resize and multiple-monitor behavior | PENDING | Owned native window and isolated local WebView implemented; no popup screenshot or native interaction validation obtained. |
| D6.1-UX-03 | Toolbar hide preference persists; visible restore control and Ctrl+Shift+B recover after restart | PENDING | Version-3 JSON migration, persistence path, recovery UI and native WebView2 key hook compile; runtime restart/hide/restore not verified. |
| D6.1-UX-04 | Pointer drag on every divider with visible horizontal-resize cue, stable native geometry, minimum widths, and persisted proportions | PENDING | 24 px target, 4 px line, grip/hover/active feedback, and final-write persistence implemented; actual mouse drag remains unverified. |
| D6.1-ENV-01 | Runtime test launcher selects disposable config, profile, cache, and diagnostics roots without overriding LOCALAPPDATA | PASS | Rust launcher prints each path and exact arguments; four fixture columns use disposable profile roots. Roots are under ignored `target/`; normal path form is passed to WebView2. |
| D6.1-ENV-02 | Current release build opens and supports targeted runtime interaction | INCONCLUSIVE | Safe launcher used the exact release executable with all roots explicit. The process exited during bundled shell child-WebView creation in the agent environment before a targetable window appeared. A separate pre-existing debug window was not inspected or controlled. Event-log diagnostics were denied by the host. No security prompt was interacted with. |
| D6.1-EVIDENCE-01 | Privacy-safe screenshots of updated settings popup, hidden-toolbar recovery, and interactive resizing | PENDING | No current-build screenshot is available; prior D1/D2 screenshots predate these changes and are not reused as current evidence. |
| D6.2-UX-01 | Low-visibility, accessible scrollbars on shell-controlled and bundled reader surfaces | PASS (source) / PENDING (runtime) | Thin track with a low-contrast thumb at rest; hover/focus increases visibility, direct thumb hover uses the accent. External WebViews do not receive this stylesheet. Host visual check remains pending. |
| D6.2-UX-02 | Reddit narrow-column rendering investigated and mitigated without site injection | INCONCLUSIVE | Owner capture shows clipped Reddit controls, but capture scale and WebView CSS viewport are unknown. Reddit columns below ~520 logical px now show width guidance; no forced minimum or script injection. Host width sweep pending. |
| D6.2-UX-03 | Consistent blue shell/UI/icon direction with accessible interaction states | PASS (source) / PENDING (runtime) | Updated light/dark tokens, settings, reader, brand mark, SVG favicon, ICO and native window icon; visual contrast/runtime appearance still needs normal-host review. |
| D6.2-UX-04 | Privacy-safe screenshots of updated palette, scrollbars, and Reddit guidance | PENDING | Agent release runtime did not produce a targetable window. No authenticated or personal-feed screenshots were used. |
| D6.2-UX-05 | Approved future Alt+mouse-wheel horizontal workspace navigation note | PASS (documented) | Recorded for a future >4-column or overflow layout; intentionally not implemented in the four-column PoC. |
| D6.1-REPORT-01 | D6.1 implementation and validation report | PASS | [D6.1 UX report](D6_1_UX_REPORT.md) records implementation, automated checks, current release executable, and runtime limitations. |
| D4-OWNER-01 | Owner-verified Bluesky main/list, Reddit home/subreddit, reorder, profile create/switch, and four simultaneous live columns | OWNER-VERIFIED PASS | Owner-confirmed on an ordinary Windows host. No personal-feed screenshots were published. Custom feeds and session restart persistence remain pending. |
| D5-STATUS-01 | RSS remains unavailable for ordinary use until essential D6 runtime security/lifecycle checks pass | PASS | Add option removed; shell backend rejects new RSS columns; refresh/article controls and cached payload delivery are gated. RSS D6 checks remain pending. |

## Evidence rule

Record PASS, FAIL, PENDING or INCONCLUSIVE separately. Missing, invalid, exploratory or source-only evidence cannot satisfy a runtime acceptance criterion. Do not repeat already accepted workflows without a regression reason. Product GO is not claimed.
