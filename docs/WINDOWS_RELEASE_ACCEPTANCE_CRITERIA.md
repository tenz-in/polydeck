# Proposed Windows Release Acceptance Criteria

**Status:** Owner-approved baseline; thresholds and required evidence remain unchanged. Not all gates have passed.
**Applies to:** Windows desktop release candidates after Phase F  
**Principle:** Full Technical GO and Product GO are independent mandatory gates. A conditional PoC closure does not pass or waive either gate.

## Technical GO

| ID | Criterion | Required evidence | Baseline status |
|---|---|---|---|
| T-01 | Cold startup median ≤4,000 ms across ten valid launches | Existing `phase_c_metrics` launch-to-four-native-view-ready method, valid four-view starts, sanitized CSV plus failed-attempt classification | **NOT MET by available result:** 7/10, median 8,619 ms. Do not relax. |
| T-02 | Four-view idle private working set ≤1,200,000,000 bytes after 300 seconds settling | Correct `PROCESS_MEMORY_COUNTERS_EX2.PrivateWorkingSetSize`, process family attribution, 300-second measured interval and raw local measurements | **PASS:** 212,938,752 bytes. Retain as regression gate. |
| T-03 | Representative active CPU mean ≤35% during the final five minutes of a 15-minute four-view workload | Interactive, representative local or approved live workload; same all-core interval method and 15-minute duration | **PENDING:** previous sample was static/exploratory; short attempt invalid. |
| T-04 | Comparative Edge benchmark completed | Same hardware, content, authentication state, durations and equivalent rendering workload; Polydeck, ordinary Edge tabs, and simultaneously visible Edge windows; process-tree CPU and private working set | **PENDING.** Preserve original comparative methodology. |
| T-05 | Normal shutdown and process-family cleanup | One/two/four views; shared/isolated disposable profiles; fixtures and approved live sites; repeated launch/close and post-soak. Require normal close/exit and absence of all original PID+creation-time family members by the existing 30-second observation limit. If the process family remains, record its natural exit time and do not claim a pass. | **INCONCLUSIVE:** one warm trial exceeded 30 seconds; exact natural exit unknown. |
| T-06 | Duplicate instance and profile conflict behavior is safe and deterministic | Simultaneous launches against disposable shared profile/config roots; verify graceful rejection/coordination or documented supported behavior; no corruption, profile takeover or orphaned process | **PENDING.** |
| T-07 | Security boundary remains intact | External-origin negative tests for privileged shell actions, privileged-origin navigation, local resources, popups, permissions and cross-profile storage; no remote-accessible privileged capability | Core shell-only tests PASS; remaining release/runtime cases stay pending. |
| T-08 | Workspace configuration is compatible and recoverable | Versioned JSON round-trip, migration, invalid values, corrupt config preservation, atomic writes, repeated workspace switching, restart restoration | Automated serialization/validation tests pass; final release migration matrix remains pending. |
| T-09 | Long-running stability | Previously approved two-hour fixture soak retained; repeat release-candidate soak and confirm memory trend, responsiveness, no deadlocks, graceful shutdown | Prior fixture result accepted for its tested build; release-candidate check pending. |
| T-10 | Current dependency and license review | Locked direct/transitive graph and advisory audit against current database; resolved warnings documented; Apache-2.0 notices included | **PENDING:** F7.2 scanned 446 locked crate dependencies with the cached RustSec database dated 2026-12-05: no vulnerability advisory, one unmaintained `chrono` warning (RUSTSEC-2026-0543). Network DNS and the read-only Cargo cache lock prevented a fresh database/index update. License notice packaging was prepared; clean-host installer validation remains pending. |
| T-11 | Ordinary workspace capacity supports up to eight columns with horizontal navigation and restart restoration | Eight native website views in ordinary mode; add/duplicate/delete/reorder/resize, horizontal movement without selection snapping, stable view state, config persistence and restart restoration; resource and process-family measurements retained as independent evidence | **Owner-approved capacity implemented; partial agent Windows synthetic evidence.** Eight loaded/restarted, horizontal offset restored, duplicate-to-eight/delete-back passed, and Add opened/canceled at 7/8. Add submission, eight-column resize/reorder, DPI, resource, stability and process-family gates remain pending. The exploratory eight-view private-working-set result (467,415,040 B) does not pass the complete matrix or alter the four-view threshold. See [F7.3 report](evidence/f7/F7_3_RC2_OWNER_REFINEMENTS.md). |

No threshold, metric, workload, sample count, or cleanup observation bound changes without explicit owner-approved change control. Exploratory, invalid, source-only, or missing evidence is not a PASS.

F7.2 has not relaxed or removed any acceptance criterion. Its current evidence and limitations are consolidated in the [F7.2 Windows RC report](evidence/f7/F7_2_WINDOWS_RELEASE_CANDIDATE.md).

## Product GO

| ID | Criterion | Required owner evidence | Baseline status |
|---|---|---|---|
| P-01 | Bluesky main feed, lists and custom feeds are usable in independent columns | Manual reading/navigation/scrolling of each workflow; multiple Bluesky columns share the intended persistent session | Main feed and list owner-verified; custom feeds pending. |
| P-02 | Reddit personalized home and communities are usable in independent columns | Manual reading/navigation/scrolling; multiple Reddit columns share the intended persistent session | Home and subreddit owner-verified. |
| P-03 | Login persistence across normal restart | Owner confirms Bluesky and Reddit remain signed in after restart; credentials, cookies and tokens are never inspected | Pending. |
| P-04 | Ordinary website authentication | Owner verifies a safe ordinary-site login and restart persistence where available | Pending. |
| P-05 | Core column workspace behavior | Add/remove/duplicate/reorder, individual unequal widths, independent navigation/scrolling, focus mode, narrow mode, workspace persistence and recovery | Owner verified resizing, unequal-width persistence, reorder and four live columns; remaining matrix recorded individually in the D6 ledger. |
| P-06 | Daily-use UI is understandable and accessible | Compact menus, keyboard/focus/Escape behavior, toolbar recovery, display scale/theme, resizing discovery and readable content density accepted by owner | Expanded-shell menus are accepted as PoC limitation; compact menus and remaining runtime checks pending. |
| P-07 | Reading-first / local-first behavior | No backend, scraping, platform APIs or dedicated publishing functionality; application remains responsive and stable in ordinary use | Architecture and scope remain compliant; release confirmation pending. |

RSS is excluded from Product GO until explicitly reprioritized and its essential security, helper lifecycle, reader/article isolation and compatibility requirements pass. LinkedIn is optional and not a release blocker.

## Distribution and release operations

- Declare supported Windows 11 versions and WebView2 runtime requirements before release.
- Compare installer and portable packaging; owner selects supported format(s).
- Validate fresh install, upgrade, rollback, launch, shutdown and uninstall on a clean supported host.
- Preserve browser profiles and workspace JSON through updates; uninstall must not silently delete user data.
- Keep application identity, Apache-2.0 license notices, metadata, icon and version information consistent.
- Define a reviewed update channel and rollback policy; do not assume silent updates, signing infrastructure or update servers without approval.
- Verify packaged executable and any required runtime helper paths; no development-only path assumptions.
- Ensure diagnostics do not capture page contents, credentials, cookies, tokens or personal URLs by default.

## Final decision rule

**Full Technical GO** requires all mandatory T-criteria to pass. **Product GO** requires all mandatory P-criteria to pass. Both must be achieved before production release. The owner may separately authorize limited Windows product development while either gate is open, but such authorization must list accepted risks and does not change the gate statuses.
