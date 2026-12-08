# Polydeck+ Roadmap

## Long-term product direction

- Build and stabilise Windows desktop first. Phase C remains strictly Windows-only.
- Consider an Android app for phones and tablets after desktop completion; begin with sideloadable APKs and reuse platform-independent Rust logic/UI components where practical.
- Treat a Chrome/Edge/Chromium extension as optional exploration without current priority. No standalone webapp is planned.
- Keep the product reading-first and local-first, with minimal dependencies and native website rendering wherever practical.
- **Primary workflows:** Bluesky main feed, user lists and custom feeds; Reddit personalised home feed and individual subreddits. Support multiple independent columns for each platform while sharing that platform's persistent authentication session.
- Preserve generic URL-based native WebView rendering and ordinary website authentication; do not add platform APIs, scraping, or dedicated publishing features.
- **Secondary:** RSS/Atom reading after the core WebView work, with a minimal dependency choice.
- **Optional future exploration:** LinkedIn. It is not part of required compatibility tests or acceptance gates.
- Continue to prioritise workspace organisation, layout options, performance, stability, and security.
- Defer dedicated posting, commenting, reactions, and cross-posting until core product maturity and separate scope approval. Website-provided interactions remain available in WebViews. Dedicated posting is optional long-term work.
- Do not introduce Android dependencies, extension infrastructure, synchronisation, or speculative cross-platform abstractions in Phase C.

## Phase A: Technical Feasibility Study

- Define the product scope and constraints.
- Compare Tauri, Wry, WebView2, and Electron using current stable release data.
- Document profiles, login/session behavior, layouts, navigation, popups, OAuth, site compatibility, RSS, security, and deployment.
- Present a recommendation, fallback order, and measurable PoC criteria.
- **Exit gate:** Approved baseline. Approved on 2026-12-05.

## Phase B: PoC Approval and Detailed Design

- Confirm the target Windows 11 build and benchmark hardware.
- Verify stable versions, Cargo features, child-WebView APIs, profile, permission, navigation, and popup controls against pinned sources.
- Separate Technical GO criteria from Product GO criteria.
- Defer RSS implementation and its dependencies until after the core Phase C architecture passes.
- Specify security capabilities, benchmark method, technical spike sequence, and fallback triggers.

**Deliverable:** [PHASE_B_DETAILED_DESIGN.md](PHASE_B_DETAILED_DESIGN.md)  
**Exit gate:** Passed. Detailed design approved at commit `4fb947c`; Phase C has separate explicit approval.

## Phase C: Technical Spikes

- Implement only the minimum harness required by the approved spike sequence.
- Prove one-window native multi-WebView geometry and lifecycle.
- Prove persistent shared and isolated WebView2 profiles.
- Prove URL, popup, permission, and remote-content isolation policies.
- Validate the native view lifecycle, shared/isolated profile security and persistence, and the production shell-only security boundary.
- Validate the retained local thresholds: ten cold launches with median ≤4 seconds; four-view idle private working set ≤1.2 GB after five minutes; representative active CPU mean ≤35% during the final approved five-minute interval.
- Run only a reduced local baseline in Phase C. Full comparative Edge benchmarking is approved for deferral to Phase D; the eventual comparison must separately model ordinary Edge tabs and simultaneously visible Edge windows.
- After the security boundary passes, perform the already-approved early Bluesky and Reddit compatibility smoke tests. Mark unavailable or unverified acceptance criteria as pending. This does not expand the Phase C spike implementation scope.
- Original Phase C exit criteria required all retained security, lifecycle, profile, geometry, and local resource thresholds to pass. The project owner approved a conditional phase transition on 2026-12-06; all four outstanding performance requirements remain mandatory in D6 and are not passed by that decision.

**Exit gate:** The owner-approved outcome is **Phase C: CLOSED — Conditional Technical GO.** Full Technical GO remains pending the four D6 items below. Product GO is assessed independently and is not implied.

**Current status (owner decision 2026-12-06):** Phase C is closed with Conditional Technical GO. Prior security, profile isolation/persistence, lifecycle, shutdown, fixture stability, authenticated compatibility, and accepted three-cycle native geometry evidence are retained. Existing output inspection found only a header-only cold-start CSV; idle/active result files and summaries are absent. All three local performance thresholds remain **PENDING / not evaluated**, and full Edge comparison remains pending. The toolbar overlap was an open D1 issue at Phase C closure; the implemented D1 shell resolves the narrow-toolbar overlap. Preserve the pinned architecture.

## Phase D: Functional PoC

- Implement one-to-four columns, workspace persistence, navigation controls, profile selection, and narrow layout.
- D1 — Application Shell and UI/UX: compact shell and token foundation implemented; visual direction accepted. The four-column picker was manually cycled through all four fixture columns in automatic narrow mode. Live border resizing across the breakpoint, 100% scaling, and a Windows System-theme preference transition remain pending.
- D2 — Column Management: owner-approved implementation retained. Rust-authoritative child geometry, stable IDs, reorder, unequal widths, equalize, focus/restore, and per-column controls remain implemented behind `native_views.rs`. The restored regression suite now runs 10 tests. External website navigation in this host and live native border resizing remain pending; see [PHASE_D_DETAILED_DESIGN.md](PHASE_D_DETAILED_DESIGN.md).
- D3 — Workspace Management: implementation accepted by the owner. The owner verified successful workspace deletion; confirmation-dialog interaction remains pending. Versioned local JSON, safe atomic writes, stable IDs, independent layouts, profile/workspace separation, active workspace restoration, and bounded inactive-view lifecycle are retained. See [D3 evidence](evidence/d3/TEST_EVIDENCE.md).
- D4 — Primary Platform Workflows: the owner verified Bluesky main feed and list, Reddit home and subreddit, column reordering, profile creation and switching, and four simultaneous live website columns on a normal Windows host (2026-12-06). Bluesky custom feeds, authentication restart persistence, broad ordinary-site authentication, and other unverified workflows remain **PENDING**. No personal-feed screenshots were published. D4's core multi-column concept is confirmed, but Product GO is not claimed; see [D4 evidence](evidence/d4/TEST_EVIDENCE.md).
- Validate Bluesky main feed, user lists, and custom feeds in independent columns that share the persistent Bluesky session.
- Validate Reddit's personalised home feed and individual subreddits in independent columns that share the persistent Reddit session.
- Keep direct generic HTTP(S) URL navigation and ordinary website authentication available through native WebViews.
- D5 — The owner conditionally accepted the compact RSS implementation for progression to D6, with no further RSS expansion. Its UI path, network refresh controls, article navigation, and cached-data delivery are now gated off until essential D6 helper, security, and reader-isolation checks pass. The dependencies and implementation remain in the repository; existing saved configuration is preserved. No HTML conversion, images, feed discovery, OPML, aggregation, authenticated feeds, read state, or advanced feed settings were added. Outstanding native refresh, reader/article, packaged-helper, advisory, and resource checks remain **PENDING** in the [D6 ledger](evidence/d6/ACCEPTANCE_LEDGER.md).
- D6.1 — Owner UX feedback package: safe user-initiated HTTP(S) `target=_blank` handling, compact owned native settings popup, persisted toolbar visibility with visible recovery and `Ctrl+Shift+B`, and a stronger divider affordance are implemented. Regression tests and the current release build pass. A disposable release launch exited during native shell WebView creation before a targetable window appeared; runtime checks remain pending/inconclusive. See [D6.1 UX report](evidence/d6/D6_1_UX_REPORT.md).
- D6.2 — Owner visual/interaction refinement: shell/reader scrollbars use a low-visibility hover/focus treatment; Reddit width guidance is available below a provisional 520 logical px; shell/settings/reader colors, app mark, favicon and native window icon use the blue palette. D6.1 behavior remains retained. Reddit's narrow responsive behavior is now an owner-accepted site limitation; see [D6.2 UX report](evidence/d6/D6_2_UX_REPORT.md).
- D6.2B–D6.2D — Native shell menu popup experiments and startup recovery investigation are retained as history. Owner reports that the menu windows remained unusable. The agent environment could not distinguish the startup candidates, so no startup root cause is claimed. D6.2E restores the owner-known-good expanded shell-panel menus from `c41c5e7` as a targeted change while retaining later unrelated work. The extra vertical space is accepted as a temporary limitation. Native popup menus and FluentOverlay scrollbar refinement are deferred to Phase F; external websites remain unstyled. See [D6.2E recovery report](evidence/d6/D6_2E_STABILITY_RECOVERY.md) and [D6 ledger](evidence/d6/ACCEPTANCE_LEDGER.md).
- D6.2E — Stability recovery: the owner confirms the recovered app is ordinarily interactive and accepts expanded-shell menus and their temporary vertical cost. Compact native menus and overlay scrollbars are deferred to Phase F.
- D6.3C — Bounded QA and PoC decision preparation: corrected process-attribution evidence and D6.3B measurements are retained. Seven valid cold-start samples had a median of 8,619 ms, missing the 4-second target. The four-view idle private-working-set criterion passed; active CPU, Edge comparison and several product checks remained pending. See [D6.3C PoC decision package](evidence/d6/D6_3C_POC_DECISION_PACKAGE.md). RSS stays disabled.
- Complete D6 technical validation: ten-launch cold-start median ≤4,000 ms; four-view idle private working set ≤1.2 GB after five-minute settling; representative active CPU mean ≤35% in the final five minutes of a 15-minute run; and full comparative Edge benchmarking. These remain mandatory for full Technical GO and before final Product GO.
- Complete the other Phase C-approved deferred validation: exhaustive authenticated live-site performance; extended daily-use narrow-column usability; Bluesky custom-feed product acceptance; and broad ordinary-site authentication compatibility (unless already established as minimum profile evidence).
- LinkedIn remains optional future exploration and is excluded from mandatory compatibility acceptance.
- Document site limitations without bypassing provider controls.

**Future approved UX enhancement (not current scope):** if a later phase supports more than four columns or introduces horizontal workspace overflow, Alt+mouse wheel should scroll that workspace horizontally. No horizontal overflow exists in the present four-column model, so this is recorded but not implemented.

## D7: Conditional PoC Closure

- **OWNER-APPROVED 2026-12-07:** Phase D / the PoC is conditionally closed and the approved Windows-only Phase F scope/order are authorized. This authorizes development, not production release. The [D7 closure record](D7_CONDITIONAL_POC_CLOSURE.md) distinguishes architectural feasibility from production readiness.
- Full Technical GO remains outstanding: cold-start target not met by the available sample, shutdown tail unresolved, and active CPU, Edge comparison, duplicate-instance and other release checks pending. The four-view private-working-set criterion passed.
- Product GO remains pending: core Bluesky/Reddit main workflows are owner-verified, while custom feeds and login persistence checks remain open.
- D7 does not convert pending or failed evidence to PASS. Full Technical GO and Product GO remain outstanding.

## Phase E: Post-PoC Decision

- **Complete:** the owner selected Option B and approved the scoped Windows-only Phase F on 2026-12-07; see the [Phase E decision](PHASE_E_POST_POC_DECISION.md).
- Development is authorized with F1 first. There is no production release authorization; all original technical/product gates stay unchanged.

## Phase F: Windows Product Development (F6.2B review gate)

F6.2B startup follow-up: the release prototype now shows startup errors and logs exact WebView/profile, Win32 overlay/GIF, and menu initialization stages. The fresh-root PowerShell launcher was agent-verified end to end: the four-view fixture window rendered and closed normally with exit code 0. The original owner failure is not conclusively attributed; owner verification with the launcher and WebView2 process-family cleanup remain pending. See [startup follow-up](evidence/f6/F6_2B_STARTUP_FIX.md). Production Feed Rewind remains unauthorized.

See the detailed [Phase F product roadmap](PHASE_F_PRODUCT_ROADMAP.md), [Windows release acceptance criteria](WINDOWS_RELEASE_ACCEPTANCE_CRITERIA.md), [prioritized backlog](PRODUCT_BACKLOG.md), and [risk register](evidence/d6/RISK_REGISTER.md).

F1 conditionally progressed with its four-second startup target still unmet and all outstanding reliability criteria retained as release gates. F2.3 is owner-accepted at the product level; individually unverified runtime criteria remain pending. F3 is deferred with Issue #2 open and no further research authorized. For F4, the owner now confirms successful functional testing of the extended multi-column review build except modifier-wheel navigation. Alt/Ctrl+wheel is deferred as a backlog enhancement for consideration near the end of Windows development; it is not a dependency of F6. This is a product-scope decision only: eight-view resource, lifecycle, persistence, DPI and other unverified technical criteria remain pending, ordinary capacity stays four, and F4 technical acceptance remains conditional. The F4.2E fix is preserved; its root cause was missing command-manifest and shell-capability permissions, and the automated command audit covers the 45 registered commands. See [F4.3 final acceptance](evidence/f4/F4_3_FINAL_ACCEPTANCE.md) and the [F4 ledger](evidence/f4/ACCEPTANCE_LEDGER.md).

F5 functional closeout is owner-accepted: manual list updates succeeded and Reddit remained free of visible advertisements in the latest browsing test. This does not imply universal effectiveness or technical acceptance. Unresolved F5 updater/runtime, launcher, CSS parser, same-URL navigation generation, performance, security, lifecycle and advisory criteria remain mandatory F7 release gates. F6.1B demonstrated bounded root-document scrolling on synthetic content. The owner reports that the isolated-world scroll prototype works wonderfully; an agent-run WebView2 synthetic fixture independently verified isolated globals, shared DOM, no call to a page-patched function, and successful normal callback completion. F6.2B's controller-wide single-flight lease prevents unresolved callbacks from accumulating; missing completion fails closed. The isolated native overlay now uses an owned non-activating layered popup and has runtime proof for target-only display, cancellation, neighbor interaction, completion hide, and 150% scale. Specific focus, resize/movement, animation preference, pending-callback shutdown and process-family checks remain open. Feed Rewind is owner-prioritized; continue with bounded, practical steps rather than another broad research cycle. Production integration and external-site execution remain unauthorized. F3 is deferred. F7 Windows Release and Phase G Android are not started. Full Technical GO and Product GO remain outstanding.

F2.2C: all legacy shell panels, forms, rendered column menus, shell geometry expansion, fallback callbacks, styles and state have been retired. Native/menu or dialog failures now display a concise notice and privacy-safe diagnostic only. No alternate interface is opened. The original native menu error from the failed F2.2B release was not logged; its precise Windows/Tauri failure stage remains inconclusive. Owner accepted the F2.2C release; individual runtime rows remain pending where unverified.

1. **F1 — Product foundation and reliability:** startup profiling/optimization; natural shutdown and WebView2 lifecycle; duplicate-instance handling; persistent profile reliability; workspace configuration compatibility; minimal privacy-safe diagnostics. Resolve or bound the existing startup and shutdown risks first.
2. **F2 — Professional UI/UX:** compact menus and correct native layering; refined toolbar/column controls; accessible display scaling and themes; safe native overlay scrollbar options only where documented and verified; preserve the approved blue design system.
3. **F4 — Extended multi-column workspace:** the owner positively reviewed the extended review build's functional behavior except modifier-wheel navigation. Alt/Ctrl+wheel is deferred as a backlog enhancement for consideration near the end of Windows development; it is not tied to F6 and is not a dependency of that package. This does not waive F4 technical criteria. Eight-view resource, lifecycle, persistence, DPI and several runtime checks remain pending, so ordinary capacity stays at four and F4 technical acceptance remains conditional. F5.1 feasibility and limited F5.2A loopback cases are accepted; F5.2D has owner functional acceptance, with technical criteria carried to F7. See [F4.3 final acceptance](evidence/f4/F4_3_FINAL_ACCEPTANCE.md), the [F4 ledger](evidence/f4/ACCEPTANCE_LEDGER.md) and [F5.2D evidence](evidence/f5/F5_2D_SECURE_COSMETIC_INTEGRATION.md).
4. **F3 — Persistent Reading Position (deferred):** GitHub Issue #2 remains open. The owner's core requirement is semantic continuity to the same previously read post after feed insertions; pixels alone do not satisfy it. F3.1C agent-side headless Edge/Chrome launch failures remain historically documented; the owner later passed all 11 synthetic Chromium scenarios. F3.1D passed its bundled WebView2 scenario. F3.1E's live WebView did not reach the approved Bluesky HTTPS origin/route, so no DOM inspection or anchor result exists. Reddit was not tested because the User Agreement prohibits the planned DOM collection without prior written consent. A dedicated interactive Bluesky test-profile procedure remains proposed but is not authorized in this F4 package. Preserve every F3 report and result, do no additional F3 research, and await owner reprioritization. See [F3.1 feasibility](evidence/f3/F3_1_READING_POSITION_FEASIBILITY.md), [F3.1B](evidence/f3/F3_1B_SEMANTIC_ANCHOR_FEASIBILITY.md), [F3.1C](evidence/f3/F3_1C_SEMANTIC_ANCHOR_RUNTIME_POC.md), [F3.1D](evidence/f3/F3_1D_WEBVIEW2_VERIFICATION.md), and [F3.1E](evidence/f3/F3_1E_LIVE_SITE_FEASIBILITY.md).
5. **F5 — Ad and tracker blocking:** GitHub Issue #1; functional closeout is owner-accepted based on successful manual updates and the latest Reddit observation. Technical, security, performance and lifecycle work remains mandatory in F7; see [F5.3 report](evidence/f5/F5_3_FINAL_ADBLOCK_ACCEPTANCE.md).
6. **F6 — Feed Rewind:** user-triggered, bounded downward scrolling within one website column; this is not semantic reading-position persistence (F3 remains deferred). F6.1B's fixed root-document mechanism has synthetic feasibility evidence. The owner reports the F6.2A isolated-world prototype works well; agent WebView2 runtime evidence confirms isolated globals, shared DOM, no page-patch call, and normal bounded callback completion. The controller-wide single-flight callback gate is fail-closed and fault-tested. The separate native overlay has synthetic runtime proof for the core target-column display, cancellation, adjacent scrolling, completion cleanup, and 150% scale. Remaining precise checks are pending and should be completed as bounded work, not used to justify another open-ended feasibility cycle. External websites and production integration remain unauthorized at this gate. Modifier-wheel navigation remains separate. See the [F6.2B report](evidence/f6/F6_2B_CALLBACK_AND_OVERLAY_FEASIBILITY.md) and [sanitized runtime trace](evidence/f6/F6_2B_RUNTIME_TRACE.txt).
7. **F7 — Windows distribution and release readiness:** installer/portable evaluation, packaging, branding, update strategy, dependency/security/performance/stability validation; Full Technical GO and Product GO remain independent mandatory release gates.

RSS remains deferred unless the owner explicitly reprioritizes it. Android is a subsequent phase after Windows completion. Browser extension remains optional future exploration; no standalone webapp is planned. No framework migration, social API, scraping, backend, synchronization, or dedicated publishing functionality is included.

- **F1 status:** startup stage recording, PID/creation-time natural-shutdown observation, and a Windows named-mutex guard for shared configuration/profile roots are implemented. F1 evidence and remaining acceptance checks are in [F1 reliability report](evidence/f1/F1_RELIABILITY_REPORT.md).
- F2.3 is owner accepted; F4.2E horizontal scrolling is owner accepted. The F4 extended-build functional review is positive, but F4 technical acceptance and ordinary eight-column capacity remain conditional/pending. F5 functional acceptance is recorded: manual updates succeeded and the latest Reddit test showed no ads, without a general effectiveness claim. F5 technical criteria remain mandatory for F7 and pending as recorded. F6.2A isolated-world scrolling is owner-reported successful and agent-verified with synthetic WebView2 evidence. F6.2B's single-flight callback gate and native overlay prototype have current runtime/test evidence, with specified items still pending. Feed Rewind remains owner-prioritized; no further broad feasibility cycle is planned. Production integration and public-site testing remain unauthorized. F7 remains unstarted. Full Technical GO and Product GO are not claimed.

## Change control

The release snapshot in [TECHNOLOGY_COMPARISON.md](TECHNOLOGY_COMPARISON.md) is dated 2026-12-05. Refresh stable versions and vendor policy pages before any dependency update, especially Tauri/Wry APIs, WebView2 runtime distribution, Electron supported releases, and OAuth/provider requirements.
