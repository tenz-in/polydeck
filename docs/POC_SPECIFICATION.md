# Polydeck+ Proof of Concept Specification

**Current status:** Phase A and Phase B baselines are approved. Phase C is closed with a **Conditional Technical GO** by project-owner decision dated 2026-12-06. Full Technical GO has not been achieved. The remaining mandatory measurements are transferred to Phase D6 below. This specification defines Phase D acceptance criteria and does not authorise Phase D implementation.

## Approved Phase C change control — 2026-12-05

The project owner approved the following criteria adjustment for Phase C. The original requirements are preserved here for traceability; deferred items remain **PENDING** until Phase D validation and may not be reported as passed.

| Original Phase C/PoC validation | Approved disposition | Phase D obligation |
|---|---|---|
| Full comparative Edge benchmarking | Defer exhaustive comparison; retain Phase C's essential local startup, private-working-set and CPU thresholds. | Compare Polydeck+ with ordinary Edge tabs and simultaneously visible Edge windows using equivalent workloads, states, duration and hardware. |
| Exhaustive authenticated live-site performance testing | Defer after the core profile boundary and persistence are proven. | Measure representative authenticated Bluesky and Reddit workloads and report site-induced cost separately from shell/runtime overhead. |
| Extended daily-use narrow-column usability testing | Defer extended user sessions; keep Phase C geometry, focus and narrow-transition checks mandatory. | Complete task-based narrow-column usability sessions at the approved display sizes and scaling levels. |
| Bluesky custom-feed product acceptance | Defer only the product acceptance workflow. | Verify a user-selected custom feed alongside the main feed and a list in independent columns sharing the Bluesky session. |
| “Ordinary site authentication persists across application restarts.” | Defer broad ordinary-site compatibility coverage. The core shared/isolated profile marker, persistence boundary and existing authenticated Bluesky/Reddit restart checks remain mandatory in Phase C. | Validate ordinary website sign-in and persistence under the existing product criterion; only broad coverage is deferred. |

This change does not waive remote-origin security, lifecycle/shutdown, shared-versus-isolated profile behavior, authentication persistence in the existing primary platform profiles, native geometry, or the three provisional local performance thresholds below. LinkedIn remains optional and is not a gate.

## Approved Phase C UI scope adjustment — 2026-12-06

The three documented snap-left/maximize cycles are accepted as evidence for Phase C native-view transition behavior: the four configured views reduce to one visible selected view and restore to four. This accepts native geometry switching and restoration for the Phase C technical gate; it does not constitute a visual-fit pass.

The temporary spike shell's toolbar-label overlap/clipping at the narrow snapped width is an unresolved UI issue assigned to **Phase D1 — Application Shell and UI/UX**. Do not spend further Phase C effort polishing the temporary spike interface. Phase D1 must resolve and verify the issue as part of the product shell; narrow daily-use usability remains pending. This adjustment does not waive any of the three local performance thresholds.

## Approved conditional Phase C closure and D6 transfer — 2026-12-06

The project owner authorises the status **Phase C: CLOSED — Conditional Technical GO.** The demonstrated native multi-WebView architecture, accepted security isolation, persistent profiles, authenticated Bluesky/Reddit compatibility, lifecycle behavior, and fixture stability are sufficient to proceed to Phase D design. This is not full Technical GO; no missing threshold is marked as passed.

| Original acceptance criterion | Phase C disposition | Mandatory Phase D6 completion |
|---|---|---|
| Cold-start median ≤4,000 ms across ten valid launches | **PENDING / not evaluated** | Run ten valid cold starts using the existing Rust utility; validate launch rows, timestamps, process attribution, normal close, and cleanup; report median against the unchanged 4,000 ms threshold. |
| Four-view idle private working set ≤1.2 GB after five-minute settling | **PENDING / not evaluated** | Use the existing corrected Rust utility; retain five-minute settling and the post-settling measurement window; use process-family `PROCESS_MEMORY_COUNTERS_EX2.PrivateWorkingSetSize`; apply the unchanged 1,200,000,000-byte maximum. |
| Four-view active CPU mean ≤35% during the final five minutes of a 15-minute representative workload | **PENDING / not evaluated** | Use the existing Rust utility and a controlled four-fixture-view workload; record the final-five-minute process-family CPU mean against the unchanged 35% threshold. |
| Full comparative Edge benchmark | **PENDING / deferred** | Compare 1/2/4 equivalent views against ordinary Edge tabs and simultaneously visible Edge windows, with matched workload, authentication state, duration, and hardware. Report application/runtime baseline separately from website-induced resource use. |

These items remain mandatory for **full Technical GO** and must pass before the final **Phase D Product GO** decision. A conditional transition changes phase sequencing only; it does not waive, revise, or pre-approve any result. No Phase C benchmark is to be repeated.

## Two independent decision gates

### Technical GO

- Native multi-WebView geometry and lifecycle work reliably.
- Shared and isolated browser profiles work correctly.
- A harmless external HTTPS marker is shared only by views assigned the same profile; isolated profiles cannot read it. Existing Bluesky and Reddit authentication remains available after normal application restarts.
- Remote content is isolated from privileged application capabilities.
- The retained Phase C local startup, idle private-working-set and active-CPU thresholds pass.

### Product GO

- Bluesky main feed, user lists, and custom feeds are usable in separate independent columns.
- Reddit personalised home feed and individual subreddits are usable in separate independent columns.
- Multiple columns for the same platform share that platform's persistent authentication session while keeping navigation and scrolling independent.
- Ordinary website authentication works and persists.
- Narrow column layouts are sufficiently usable for daily browsing.

RSS/Atom is a secondary Phase D reading feature; it is evaluated separately from the primary platform workflows. LinkedIn is optional future exploration and is not part of mandatory testing or acceptance. Technical GO does not imply Product GO. Failure of the primary workflows means the product PoC did not succeed even if its shell and security model are sound.

## Initial stack and scope

- Tauri 2.13.0 with Rust-created child WebViews via Tauri/Wry and Microsoft WebView2 Evergreen on Windows 11.
- Include the Tauri `unstable` Cargo feature because `Window::add_child`/multiwebview is gated by it; treat this as an explicit API-churn risk.
- Minimal local workspace chrome only. No frontend framework, backend, database, social APIs, scraping, or OAuth integration.
- Initial Phase C spike proves only native geometry/lifecycle, profiles, persistence, and isolation. Do not add an RSS parser, HTTP client, or RSS-specific dependency to this spike.
- RSS/Atom is a secondary feature implemented in the owner-authorized compact D5 package using the approved dependency pins. Essential native refresh/reader isolation checks remain pending before ordinary use. RSS does not substitute for D6 full Technical GO requirements; see [D5 acceptance report](evidence/d5/D5_ACCEPTANCE_REPORT.md) and [D6 ledger](evidence/d6/ACCEPTANCE_LEDGER.md).

## Functional product scope for Phase D

1. Create, remove, reorder, and resize one to four site columns.
2. Persist workspace configuration locally and provide back, forward, reload, loading/error state, and open externally.
3. Provide shared or isolated profile selection with clear meaning: same profile shares cookies/storage; separate profile does not.
4. Support a narrow mode with one visible selected site column and an in-shell column selector. Let the user choose this mode at wider window sizes too.
5. Manually validate Bluesky main feed, user lists, custom feeds, Reddit personalised home feed and subreddits, and ordinary authenticated websites.
6. Support multiple independent columns from the same platform. Those columns share their platform's persistent profile/session while keeping navigation, scroll position, and column selection independent.
7. Treat RSS/Atom as a secondary feature: accept user-supplied HTTPS RSS/Atom feeds and display bounded entry text/metadata, with HTML summaries omitted in the PoC. Use the approved separate article WebView design; do not scrape article bodies. Native runtime acceptance remains pending at the D5 review gate.
8. LinkedIn compatibility is optional future exploration, not a required check. Do not conduct native LinkedIn OAuth in a WebView.

## Technical acceptance criteria

These are proposed project thresholds, not vendor guarantees. Use the same Windows 11 x64 machine, record OS build and WebView2 Runtime/Edge versions, and keep results separate from product workflow outcomes.

| Area | Pass threshold |
|---|---|
| Multi-view | Four HTTPS views render together in one native window. Add/remove/reorder/resize and focus work through a 30-minute session without app crash or blank/stale view. |
| Layout geometry | At 1920×1080 and 1280×720, all four views remain operable. Below 900 px client width, the app switches to one selected site view plus a visible selector. No shell overflow at 100%, 125%, and 150% Windows scaling. Phase C accepts the tested native view switching/restoration only; the temporary spike toolbar overlap/clipping is unresolved and assigned to Phase D1, not marked passed. |
| Navigation | Back, forward, reload, direct HTTP(S) URL entry, redirects, and popup policy pass with controlled pages. Unsupported schemes are blocked and reported. |
| Profile/session | Login state in one view appears in another view with the same profile ID and survives a normal app restart. A different profile stays isolated. Test with at least two ordinary sites. |
| Same-platform session sharing | At least two Bluesky child WebViews and two Reddit child WebViews can be open together, each platform's views use the same persistent profile, and their authentication survives restart. Bluesky and Reddit remain separate profile groups. |
| Independent column state | Navigating or scrolling one column does not navigate or scroll another same-platform column; the other column retains its own page position and remains usable. |
| Isolation | Security checks in [SECURITY_ARCHITECTURE.md](SECURITY_ARCHITECTURE.md) pass. Remote content cannot call local commands or access filesystem/app capabilities. |
| Stability | A four-view, two-hour run with standard navigation and layout changes has no application crash or unrecovered WebView process failure. |
| Startup | Cold start to interactive shell at or below 4 seconds, median of 10 launches; warm startup measured separately. Evergreen runtime is already installed. |
| Resource | With four idle representative pages after 5 minutes, total app-related process-tree private working set is at or below 1.2 GB. With four pages active for 15 minutes, mean process-tree CPU over the final 5 minutes is at or below 35%, excluding video playback. Report median and peak as well as pass/fail. |
| RSS, only in Phase D | If approved, valid RSS 2.0, Atom, malformed, oversized, redirect, timeout, and blocked local URL cases do not crash the app; entries render as text and links open normally. |

## Product acceptance criteria

Product GO is assessed from its own workflow evidence and reported separately from full Technical GO. Neither gate implies the other. The final D7 decision requires both gates to pass before production development is considered. At minimum, use task-based manual sessions on the target machine at 1280×720 and 1920×1080 with 100% and 150% Windows scaling. Record completion, errors, whether the site itself displays a checkpoint, and participant notes. Do not automate around provider controls.

| Workflow | Product GO criterion |
|---|---|
| Bluesky main feed | User sees their personalised main feed, scrolls it, and keeps it usable while another Bluesky feed is open in a separate column. |
| Bluesky user lists and custom feeds | User can reach at least one list and one custom feed they already use, display them in separate columns alongside the main feed, switch between columns, and browse each without re-authentication. |
| Reddit home feed and subreddits | User sees their personalised home feed and at least one community (subreddit) in separate columns, scrolls/navigates each independently, and remains authenticated in both. |
| Same-platform session reuse | After a normal application restart, the user remains authenticated in Bluesky and Reddit columns. Adding or navigating another column on the same platform does not prompt for a separate sign-in. |
| Ordinary website authentication | User signs in to two ordinary websites and both sessions persist after closing and reopening Polydeck+. |
| Narrow layouts | At 1280×720, user can choose selected-column mode, identify and operate the active site, reach every other column, and switch without horizontal scrolling the app shell. At least three of four representative tasks complete without layout-related failure. At 1920×1080, four-column browsing remains operable. |
| Secondary RSS/Atom | If included in Phase D, user can add a feed they choose and read its entries. This is evaluated as a secondary capability and does not replace or waive any Bluesky or Reddit primary criterion. |

LinkedIn is optional future exploration and has no mandatory acceptance row or Product GO dependency.

“Usable” requires the stated user workflow to complete in the page itself. A page load alone is not a pass. Site login checks, rate limits, blocks, or browser incompatibility must be recorded as failures/limitations; they must not be bypassed.

The product criteria above remain the approved original product goals. The Phase C change-control table only defers specified validations to Phase D; it does not waive Product GO requirements.

## Comparative benchmark methodology

Compare Polydeck+ to Microsoft Edge on the same Windows 11 x64 hardware and display. Record CPU, RAM, GPU, Windows build, power mode, Edge version, and WebView2 Runtime version. Use equivalent signed-in states for the same test account(s), identical URLs, viewport dimensions, DPI, network, and browser engine version wherever possible. Re-authenticate through the normal user flow in each browser; do not copy cookies between products.

### Scenarios and duration

For both Polydeck+ and Edge, measure one, two, and four simultaneous views/tabs using the same ordered primary workflows: Bluesky main feed plus a user list/custom feed, Reddit home feed plus a subreddit, and an ordinary authenticated site. Where multiple columns use the same platform, they must share that platform's browser profile while preserving independent navigation and scroll position. Keep the same pages, account states, viewport dimensions, and order for each view count. Do not add extensions to Edge, copy cookies between products, or inject scripts into provider pages.

For each view count, run 10 cold launches and 10 warm launches. After loading, collect five minutes of settled idle data, then 15 minutes of a standardized active browsing task (same manual scroll/open/back cadence). For stability, run the four-view/four-tab scenario for two hours with the same periodic navigation and layout tasks. Repeat each benchmark run three times and report median, range, and outliers.

### Measurements

- Cold and warm launch-to-interactive-shell time.
- Total process-tree private working set and peak memory: Polydeck+ host plus its WebView2 renderer/GPU/network subprocesses; Edge browser plus all renderer/GPU/network subprocesses.
- Mean and peak CPU during settled idle and standardized active periods.
- One, two, and four site views/tabs, including the same URLs and account states.
- Stability: crashes, hung pages, renderer recovery, navigation failures, and task completion.
- Responsiveness: record time from shell action to visible navigation start and column layout change; report median and p95 across at least 30 actions per run.

### Separating shell/runtime overhead from website cost

For both applications, measure a blank shell with zero site pages, then one/two/four blank WebViews or blank tabs, then the equivalent loaded sites. For each view count, estimate website-induced resource use as `loaded-site measurement − blank-view baseline`; estimate host/shell overhead as the zero-site baseline plus blank-view cost. Report both estimates and actual total consumption. These are comparative estimates: Edge process sharing and WebView2 process attribution can make per-page ownership imperfect. Capture process IDs and parent/child trees; do not present estimated website cost as exact accounting.

Store raw per-second samples in CSV with run ID, platform, view count, scenario, elapsed time, memory, CPU, and event markers. Keep the test matrix and measurement tooling fixed between runs. Do not run this benchmark until Phase C implementation is approved and available.

## Stop/go and fallback order

- **Technical GO:** All four technical gate bullets and technical thresholds pass.
- **Product GO:** All product workflows pass after Technical GO. If not, report product failure independently.
- **Fallback 1 — Tauri to Wry:** Tauri's unstable child-WebView APIs or wrapper lifecycle prevent reliable geometry, lifecycle, or profile behavior, while direct Wry can meet the security and profile criteria.
- **Fallback 2 — Wry to direct WebView2:** Wry lacks a required Windows-specific profile, popup, or permission control and direct WebView2 can address it with an acceptable native-code burden.
- **Fallback 3 — direct WebView2 to Electron:** Chromium consistency and mature multi-content session APIs become hard requirements and the runtime size/Rust tradeoff is accepted.
- **Stop:** The remote-content boundary cannot be demonstrated or target-site use would depend on bypassing provider restrictions.
