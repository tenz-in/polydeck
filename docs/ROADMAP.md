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
- D4 — Primary Platform Workflows: implementation was accepted by the project owner on 2026-12-06 for progression to D5 design. The compact Add Column panel offers Bluesky, Reddit, and Website presets with editable URL/title and profile choice. Live Bluesky/Reddit workflows, shared-session persistence, ordinary-site authentication, and remaining runtime checks remain **PENDING** because the owner is unavailable for manual testing. D4 acceptance does not imply Product GO; see [D4 evidence](evidence/d4/TEST_EVIDENCE.md).
- Validate Bluesky main feed, user lists, and custom feeds in independent columns that share the persistent Bluesky session.
- Validate Reddit's personalised home feed and individual subreddits in independent columns that share the persistent Reddit session.
- Keep direct generic HTTP(S) URL navigation and ordinary website authentication available through native WebViews.
- D5 — RSS/Atom is split into three reviewable packages. **D5.1 remains open at the D5.1C review gate.** D5.1C adds approved direct `quick-xml = 0.42.0` only to the isolated spike, proves bounded structural preflight before feed-rs, and adds a Windows-owned resolver helper with a four-second child deadline, kill-on-close ownership, and a two-worker/four-queued refresh pool. Controlled HTTPS/TLS, resolver-to-connector pinning, queue saturation/cancellation, and resolver-child shutdown tests pass. The Tauri-bundle helper launch, behavior under an actually stalled Windows DNS provider, and fresh advisory-database synchronization remain documented limitations; cached cargo-audit returned zero findings but used a stale database, while current RustSec entries confirm quick-xml 0.42.0 is in the patched range. See [D5 acceptance ledger](evidence/d5/ACCEPTANCE_LEDGER.md) and [D5.1C evidence](evidence/d5/D5_1C_BLOCKER_RESOLUTION.md), preserving [D5.1B](evidence/d5/D5_1B_SECURITY_HARDENING.md) and [D5.1](evidence/d5/D5_1_TECHNICAL_SPIKE.md). The D5.1C report recommends D5.2 GO for owner review only; D5.2 — Column integration and reader UI — and D5.3 — Cache, refresh lifecycle and quality assurance — remain unauthorized. No production dependencies, profiles, workspaces, or website behavior changed. The architecture baseline is [PHASE_D5_RSS_ATOM_DESIGN.md](PHASE_D5_RSS_ATOM_DESIGN.md). RSS remains secondary and does not replace or waive D6's full Technical GO requirements.
- Complete D6 technical validation: ten-launch cold-start median ≤4,000 ms; four-view idle private working set ≤1.2 GB after five-minute settling; representative active CPU mean ≤35% in the final five minutes of a 15-minute run; and full comparative Edge benchmarking. These remain mandatory for full Technical GO and before final Product GO.
- Complete the other Phase C-approved deferred validation: exhaustive authenticated live-site performance; extended daily-use narrow-column usability; Bluesky custom-feed product acceptance; and broad ordinary-site authentication compatibility (unless already established as minimum profile evidence).
- LinkedIn remains optional future exploration and is excluded from mandatory compatibility acceptance.
- Document site limitations without bypassing provider controls.

**Exit gate:** D7 records **full Technical GO** and **Product GO** independently. All mandatory criteria must pass before production development is approved; a conditional Phase C transition or a technical pass alone is not product success. D1, D2, and D3 are owner-approved. D4 is conditionally accepted for progression to D5 design while live product acceptance remains pending. D5.1C is at its technical review gate; it recommends D5.2 GO for owner review only. D5.2 and D5.3 have not started.

## Phase E: Post-PoC Decision

Review reliability, site compatibility, runtime update burden, support expectations, and distribution costs. Decide whether to harden the prototype, change technology, narrow supported sites/platforms, or stop. Production work, signing, public release, and any account/data features require a separate scope decision.

## Change control

The release snapshot in [TECHNOLOGY_COMPARISON.md](TECHNOLOGY_COMPARISON.md) is dated 2026-12-05. Refresh stable versions and vendor policy pages before any dependency update, especially Tauri/Wry APIs, WebView2 runtime distribution, Electron supported releases, and OAuth/provider requirements.
