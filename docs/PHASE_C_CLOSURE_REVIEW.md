# Polydeck+ Phase C Closure Review

**Latest decision (2026-12-06): Phase C CLOSED — Conditional Technical GO.** The project owner approved transition to Phase D design based on the demonstrated architecture and accepted security, profile, authentication, lifecycle, stability, and geometry evidence. Full Technical GO is not claimed; cold-start, four-view idle private-working-set, active-CPU, and full comparative Edge validation remain mandatory in Phase D6. The historical review and original thresholds remain below for traceability.

**Status:** Phase C closed conditionally; full Technical GO remains pending D6 evidence.

**Evidence date:** 2026-12-06

**Baseline:** `0fe9ebc`
**Scope:** Windows desktop technical spikes and the owner-approved Phase C closure/Phase D validation transfer recorded below. Original performance thresholds are preserved.

## Decision summary

The evidence supports retaining Rust, Tauri 2.13.0, and native WebView2 for the functional PoC. No architecture fallback trigger has been demonstrated. Accepted evidence includes four-view fixture behavior, external HTTPS profile isolation, authenticated Bluesky/Reddit restart behavior, prior lifecycle and shutdown checks, and the two-hour fixture stability run. The project owner approved a conditional transition to D1–D7 design while preserving the unfinished performance acceptance criteria for D6.

**Full Technical GO under the original criteria: NOT ACHIEVED.** The cold-start, four-view idle private-working-set, active-CPU, and comparative Edge results remain pending. Their missing results are not measured threshold failures. This remains an evidence gap, not a demonstrated architectural failure.

**Product GO: PENDING.** The core authenticated feeds have been observed, but the approved usability, custom-feed, community, ordinary-site authentication, and narrow-layout acceptance work is not complete.

**Historical note:** When this review was first drafted, the change-control proposal and Phase D design were pending review. The project owner subsequently approved the conditional Phase C closure and D6 transfer. The Phase D design draft is included below as a separate review artifact; no implementation is authorized.

## Initial closure evidence ledger (historical)

This point-in-time ledger is preserved for traceability. Later evidence and the 2026-12-06 owner-approved conditional closure below supersede any conflicting status in this initial review.

| Area | Status | Evidence and limits |
|---|---|---|
| Rust/Tauri/native WebView2 build | **PASS** | Pinned application and the test-only external-profile-probe build compile. No dependency or runtime architecture migration was made. |
| Native one/two/four-view creation | **PASS, fixture scope** | The corrected nine-trial matrix verified 1, 2, and 4 native fixture views. See [Phase C benchmark](PHASE_C_BENCHMARK.md) and raw alias-attributed CSV evidence. |
| Two-hour four-view fixture stability | **PASS, fixture scope** | 121 one-minute samples across 7,227.6 seconds; no observed application crash or unrecovered view failure; natural process-family cleanup and matching `RunEvent::Exit`. This already-successful test was not repeated. |
| Repeated close/shutdown matrix | **PASS, fixture scope** | The prior corrected nine trials exited normally for 1, 2, and 4 views, with process-family cleanup. No benchmark trial was repeated for this review. |
| Two older test instances | **PASS for current cleanup; historical cause INCONCLUSIVE** | Current window inventory showed no Polydeck window; process inspection found no old `polydeck-plus.exe` instance before the new probe launch. The older instances are consistent with stale synthetic-close benchmark artifacts, but their historical origin cannot be proven. No unrelated process was terminated. |
| Authenticated Bluesky and Reddit close/restart | **PASS, manual real-account check** | Both sites showed the user's personalised feeds in separate native views. The app was normally closed and restarted twice; both feeds were again available without a login prompt. No credential, cookie, token, or post content was inspected or retained. No account action was taken. |
| Shared and isolated profile marker in local fixture | **PASS, fixture scope** | Existing fixture evidence shows shared views retain shared marker state and isolated views retain separate state across restart. This is not a substitute for the direct HTTPS cross-profile test. |
| Direct external HTTPS cross-profile isolation | **PENDING / INCONCLUSIVE** | A narrowly scoped test-only localStorage marker was added behind `--phase-c-external-profile-probe`, with no privileged IPC exposed. The attempted run produced no inspectable Polydeck window or marker report; no pass is claimed. See [probe source](../src/main.rs). |
| Existing external-origin security negatives | **PASS, tested scope** | Prior controlled external HTTPS tests denied shell command invocation, navigation to the privileged app origin, local-file navigation, popups, and geolocation. These results do not cover cross-profile storage access. See [security architecture](SECURITY_ARCHITECTURE.md) and prior Phase C evidence. |
| Cold-start threshold, 10 launches | **PENDING** | Required median is ≤4,000 ms. No valid new ten-launch series was produced for this review. A host PowerShell execution policy prevented the checked-in measurement script from running; no policy was changed or bypassed. |
| Four-view idle private working set | **PENDING** | Required maximum is ≤1,200,000,000 bytes after five minutes. Existing `private bytes`/working-set records are not the required private-working-set metric and cannot substitute. Windows `PROCESS_MEMORY_COUNTERS_EX2.PrivateWorkingSetSize` is the planned metric; the host's Process performance-counter set was unavailable. |
| Representative active CPU | **PENDING** | Required four-view active run is 15 minutes with the final-five-minute mean ≤35% across the process family. Existing short idle samples are not representative active measurements. |
| Geometry, resize, focus, keyboard, narrow transition | **PENDING** | Existing controlled geometry evidence is limited. This review did not complete the requested remaining resize/focus/narrow checks. |
| Comparative Edge baseline | **PENDING** | No valid comparison is available. It must distinguish ordinary Edge tabs from simultaneously visible Edge windows and use equivalent fixture workloads, authentication states, duration, and hardware. |
| Product acceptance: Bluesky custom feeds, Reddit community, narrow daily use | **PENDING** | Main Bluesky and Reddit personal feeds were observed. Custom-feed product usability, Reddit community product acceptance, and extended narrow-column use remain untested. |
| Ordinary website authentication | **PENDING** | No controlled ordinary-site account/fixture persistence result is claimed in this closure review. |

Privacy-safe four-column screenshot and the previously recorded raw benchmark files are linked from [Phase C benchmark evidence](PHASE_C_BENCHMARK.md). No screenshot of a personalised feed is saved in the repository.

## Lifecycle and shutdown findings

The prior synthetic-close runner had generated misleading shutdown evidence. The corrected benchmark uses a verified owned root window, foreground ownership checks, normal Alt+F4, a matching Tauri `RunEvent::Exit`, and natural recursive process-family cleanup. Its nine completed trials passed. The two older instances were no longer present during this review; the available evidence cannot distinguish definitively between stale synthetic-close artifacts and other prior test leftovers, but no currently running orphan was found.

The manual authenticated-site check is separate from the fixture matrix: Bluesky and Reddit displayed their personalised feeds, the native app was closed normally, and both remained available after relaunch. This confirms tested-session persistence, but does not replace multi-run process-family attribution or a complete one/two/four-view shutdown matrix with live authenticated content.

No forced termination was used to implement or validate application shutdown. No unrelated Edge/WebView2 process was terminated. Existing profile data was left intact.

## Security findings

The production boundary remains a local privileged shell and remote site views without shell capabilities. Navigation remains restricted to approved HTTP(S) destinations; popups and unneeded permissions are denied. Existing external-origin negative checks passed within their documented scope.

The newly attempted HTTPS marker test is **not a pass**. It must be rerun with visible test views and a clean, isolated test profile. Expected observations: first shared view writes a harmless marker, second shared view reads it; first isolated view cannot see the shared marker, and second isolated view reads only the isolated marker. The marker must be scoped to the controlled test run and removed by normal disposable-profile cleanup after all views close. No actual browser authentication storage may be read or altered.

The test hook only writes and displays a fixed localStorage marker when an explicit command-line flag is present. It adds no command, Tauri capability, filesystem access, or remote-callable privilege. The probe is test instrumentation, not a shipped product feature.

## Performance baseline and limitations

The existing short fixture trials report mean process-family **private bytes** of 137.4 MiB, 169.9 MiB, and 251.2 MiB for one, two, and four views respectively. Four-view mean working set was 590.5 MiB. The two-hour fixture soak reported mean private bytes of 265.8 MiB, a first-to-last decile change of −1.5 MiB, and mean idle CPU of 0.0893% across all cores.

These are preliminary application-only fixture results. `PrivateUsage`/private bytes and working set are not private working set. Short CPU samples rounded to zero are inconclusive. They do not validate the four-view idle private-working-set threshold, cold startup, active CPU, response-time requirements, live-site resource demand, or a comparison with Edge. No comparative performance conclusion is made.

The new reproducible host-side measurement script is [phase-c-essential-metrics.ps1](../scripts/phase-c-essential-metrics.ps1). It rejects zero/unattributed samples, verifies the launched executable and four-view title, attributes descendants through a Toolhelp32 process snapshot, and records private working set using `PROCESS_MEMORY_COUNTERS_EX2`. It remains unexecuted because this host's PowerShell execution policy blocked running the script; the policy was not changed. Its output must be reviewed after a normal policy-approved run before the data can count as validated evidence.

## Architecture review

**Approved architecture retained:** Rust + Tauri 2.13.0 with its pinned `unstable` child-WebView feature, Wry 0.58.2 through the locked Tauri dependency graph, and Evergreen WebView2 on Windows 11. Profile identifiers/data directories, per-view navigation checks, popup denial, permission denial, and shell-only capability configuration remain in use. No fallback was justified.

**Deviation:** Phase B called for unstable child-WebView API calls to be contained in one narrow module (example: `native_views.rs`). The current implementation keeps the child creation, layout, and lifecycle API use across functions in `src/main.rs`. This is a maintainability/API-churn containment deviation, not an observed runtime or security failure. No broad refactor was undertaken. Before accepting a Tauri/Wry update, move or encapsulate these unstable calls behind the small compatibility seam described in Phase B, subject to review.

## Change-control proposal: defer selected validation to Phase D

The following are **proposed deferrals only**; they remain pending under the approved criteria until the user approves a criteria change:

| Activity | Proposal | Feasibility impact |
|---|---|---|
| Full comparative Edge benchmarking | Move the exhaustive 1/2/4-view, cold/warm, idle/active, tab/window, repeat-run comparison to Phase D. Keep the Phase C reduced Polydeck baseline and required local thresholds. | Deferral does not decide native API, security, or session feasibility, but prevents any claim of a relative Edge resource/performance advantage. |
| Exhaustive authenticated live-site performance | Move longer authenticated feed performance matrices to Phase D. | Does not compromise basic WebView feasibility if profile persistence and essential local thresholds are established first; it leaves site-specific resource costs unknown. |
| Extended daily-use narrow-column testing | Move prolonged user-session usability to Phase D. Keep basic resize, focus, keyboard, and narrow-mode geometry as technical checks now. | Product usability is deferred; native bounds and focus feasibility still require a basic technical pass. |
| Bluesky custom-feed product acceptance | Move user workflow acceptance for a custom feed to Phase D. | Does not undermine the generic URL/WebView architecture decision, but remains a required product gate for the primary platform scope. |
| Ordinary website authentication compatibility | Move broad ordinary-site compatibility to Phase D, while retaining the minimum controlled shared/isolated profile and persistence checks needed to establish the browser profile boundary. | Broad compatibility can be deferred. Removing all ordinary-site session validation would weaken evidence for generic authentication behavior and should not be done without approving revised technical criteria. |

This proposed adjustment could preserve a defensible technical feasibility decision only if essential security isolation, lifecycle/geometry checks, authenticated restart behavior, and the original local performance thresholds pass or the thresholds are explicitly revised. The direct HTTPS profile isolation check and several thresholds remain pending today, so this report does not recommend Technical GO yet.

## Gate recommendation

### Original approved criteria

**Technical GO: NO-GO / incomplete.** No essential architectural failure is demonstrated, but essential external-origin profile isolation and the documented cold-start, idle private-working-set, active CPU, and geometry criteria have not all passed. No fallback migration is triggered by the current evidence.

**Product GO: PENDING.** The required Bluesky custom-feed, Reddit community, and narrow-column daily-use criteria are not complete. LinkedIn remains optional and is not part of the gate.

### Proposed revised criteria (approval required)

After approval of the change-control proposal, the product may defer the specified full comparative/live-site and usability work to Phase D. This review recommends keeping security isolation, lifecycle/geometry, persistent authentication in the existing Bluesky and Reddit profiles, and the provisional local startup/memory/CPU limits as Phase C technical requirements. Under that proposed gate, the current status is still **NO-GO / incomplete** until the external HTTPS isolation test, essential resize/focus checks, and required startup, idle private-working-set, and active CPU measurements pass.

## Required closure work

1. Re-run the test-only HTTPS marker probe in a visible controlled session and retain a privacy-safe PASS/FAIL evidence record.
2. Complete resize, keyboard focus/input, and narrow-mode transitions on controlled fixture pages.
3. Run the approved cold-start ten-launch measurement and five-minute four-view idle PWS measurement under an allowed host execution environment; run the representative active CPU workload.
4. Review the proposed criteria change. Until approved, evaluate the original acceptance criteria.
5. Reassess Technical GO and only then decide whether to prepare Phase D detailed design. Phase D implementation remains unauthorized.

## Approved scope adjustment and final assessment — 2026-12-05

The project owner approved the deferrals listed in the earlier change-control proposal. The proposal is now **APPROVED** and the acceptance criteria were updated in [POC_SPECIFICATION.md](POC_SPECIFICATION.md) and [ROADMAP.md](ROADMAP.md). Deferred work remains pending; the earlier text above is preserved as the review history.

### Final evidence ledger

| Check | Status | Evidence and limitation |
|---|---|---|
| External HTTPS shared/isolated marker | **PASS** | Four native views on `https://example.com` showed A/B shared marker visibility, C isolated from A/B, and D sharing only the isolated marker. The markers were harmless `localStorage` test values in a disposable profile. No authentication storage was inspected. |
| Remote-origin privileged IPC | **PASS, prior negative-test scope** | Existing external-origin test evidence denied the shell command. The marker probe added no command, capability, or remote-callable test privilege. |
| Existing navigation, file, popup and permission restrictions | **PASS, prior test scope** | Existing negative tests blocked privileged-shell navigation and `file:` navigation, denied popups and geolocation, and denied the shell command. This session did not repeat them. |
| Disposable probe profile cleanup | **PENDING final instance** | The first marker-probe run exited normally and cleanup completed. A later geometry-only probe instance is minimized and awaiting normal close; its profile must not be removed while WebView2 is using it. |
| Native four-view rendering/geometry | **PASS, representative** | Four HTTPS views rendered in one native window throughout the direct profile probe. |
| Independent scroll and keyboard focus | **PASS, representative** | Scrolling and PageDown in A, then B, moved each column independently while C/D stayed at their prior positions. |
| Window resizing and automatic narrow transition | **PENDING** | Maximize/restore and width-threshold transitions were not captured as a reliable measured change; the UI bridge's attempted resize interaction did not establish the client width. The existing code threshold is not itself runtime evidence. |
| Existing authenticated Bluesky/Reddit persistence | **PASS, earlier manual evidence** | The already-approved manual sign-in and restart check showed both personalised feeds after relaunch. No credentials, cookies, or tokens were inspected or stored. |
| Cold start, ten launches, median ≤4 seconds | **PENDING / INCONCLUSIVE attempt** | No valid sample was recorded. The first corrected harness attempt overrode `LOCALAPPDATA`; Tauri's setup panicked while creating WebView2 (`0x800705B4`). The zero-sample CSV is intentionally rejected. The harness was changed to pass an explicit disposable profile root without changing `LOCALAPPDATA`, but a valid ten-launch series has not been completed. |
| Four-view idle private working set ≤1.2 GB after five minutes | **PENDING** | No valid five-minute sample exists. The metric is `PROCESS_MEMORY_COUNTERS_EX2.PrivateWorkingSetSize`; private bytes and total working set are not substitutes. |
| Active CPU mean ≤35% over approved final five-minute interval | **PENDING** | No valid 15-minute controlled active run was completed. |
| Lifecycle and two-hour fixture stability | **PASS, prior evidence** | The already-successful nine shutdown trials and two-hour fixture soak are retained from prior Phase C evidence and were not repeated. |
| Full Edge comparison and deferred product validation | **PENDING, approved for Phase D** | Full Edge tabs-versus-visible-windows comparison, exhaustive authenticated live performance, extended narrow daily-use, Bluesky custom-feed product acceptance, and broad ordinary-site authentication are deferred per the approved change control. |

The existing privacy-safe [four-column fixture screenshot](evidence/phase-c-fixture-four-column.jpg) shows the app geometry. No screenshot of authenticated feeds is included. The external-marker probe screenshot was observed live but not saved as a repository image; the reproducible observations are recorded in [the 2026-12-05 evidence ledger](evidence/phase-c-final-validation-2026-12-05.md).

### Technical and product decision

**Technical GO under the approved adjusted criteria: NO-GO / incomplete.** Shared/isolated profile behavior, remote-origin shell isolation in the previously tested scope, representative independent view interaction, and earlier fixture lifecycle checks pass. Window resize/narrow transition and all three retained local performance thresholds are still pending. No demonstrated architecture failure or fallback trigger exists; retain the pinned Rust/Tauri/WebView2 architecture.

**Product GO: PENDING.** The five approved Phase D deferrals remain product requirements, not passes. Phase D implementation is not authorized. A Phase D detailed design is conditional on Technical GO; because that gate was not achieved, no `PHASE_D_DETAILED_DESIGN.md` is issued at this closure gate.

### Architecture review

Tauri 2.13.0, Wry 0.58.2, Rust and WebView2 remain in place with the shell-only capability boundary. The existing deviation is unchanged: unstable child-WebView calls remain distributed in `src/main.rs`; the planned narrow `native_views.rs` compatibility seam is still required before broad product work. This is not a demonstrated functional or security defect. The measurement harness now passes a disposable profile root via a test-only process argument instead of overriding `LOCALAPPDATA`; it adds no web capability or dependency.

### Remaining Phase C exit work

1. Complete a reliable resize plus <900-logical-pixel transition check.
2. Complete ten valid cold-start samples using the corrected disposable-profile harness.
3. Complete the five-minute four-view idle private-working-set check and 15-minute active CPU run.
4. Reassess the technical gate only after these results exist. Full Edge and the approved product-validation items remain Phase D pending.

## Final runtime measurement addendum — 2026-12-05

This addendum supersedes the pending cleanup and geometry entries above. It does not revise the approved acceptance thresholds or the five approved Phase D deferrals.

| Check | Status | Latest evidence |
|---|---|---|
| Disposable profile probe close/cleanup | **PASS** | The remaining probe was closed normally with Alt+F4. The probe executable was absent afterward and its disposable external-profile directory was absent. The authenticated Bluesky and Reddit profile roots were not opened or changed. |
| Resize and narrow transition behavior | **PASS, representative geometry** | Three repeated Windows snap-left/maximize cycles switched the title state from four configured/four visible native views to four configured/one visible, then restored all four. The selected HTTPS site remained visible in narrow mode; all four reappeared after restore. The screen was 1920×1080 at 125%; half-screen snap is nominally 768 logical pixels. Exact client width was not instrumented. |
| Narrow shell chrome fit | **UNRESOLVED, deferred to Phase D1** | Toolbar labels overlapped/clipped in the temporary spike at the narrow snapped state. Per the approved UI scope adjustment, this is not a Phase C visual-fit pass and is assigned to Phase D1. |
| Cold-start median, 10 launches ≤4,000 ms | **PENDING / INCONCLUSIVE** | A single agent-sandbox attempt timed out during WebView2 setup (`0x800705B4`) before a valid sample. No retry was made. The header-only CSV is rejected. |
| Four-view idle private working set ≤1,200,000,000 bytes after settling | **PENDING** | Source review found the Rust `idle4` mode had no distinct settling period. It has been corrected to run ten minutes and apply the threshold only to the second five-minute measurement window. The revised utility still requires a host-side run. |
| Four-view active CPU mean ≤35%, final five minutes of 15 minutes | **PENDING** | No valid sample. |
| Disposable-root configuration | **PASS, source inspection** | `PHASE_C_TEST_TEMP_ROOT` selects the utility's explicit disposable profile base; each launch passes a unique `--phase-c-test-profile-root`. The utility reads but does not override `LOCALAPPDATA`, which remains the source for the lifecycle diagnostic trace. |

Detailed observations and a host-side procedure are in [the final runtime evidence record](evidence/phase-c-final-runtime-2026-12-05.md). The idle sampling correction is a narrowly targeted measurement-harness fix; no product architecture, security boundary, dependency, or authenticated profile changed.

### Final Technical decision under the approved criteria

**Technical GO: NO-GO / incomplete.** Prior security, external profile isolation, authenticated-session persistence, shutdown and soak results remain accepted. The accepted native geometry transition/restoration check passes. The toolbar overlap is an unresolved temporary-spike UI issue assigned to Phase D1 and is not counted as a visual-fit pass or a Phase C blocker under the approved adjustment. Cold startup, idle private working set, and active CPU still lack valid host measurements. These are evidence gaps; no failure of the approved Rust/Tauri/WebView2 architecture has been demonstrated, so no fallback is triggered.

**Product GO: PENDING.** The full Edge comparison, exhaustive authenticated performance, extended narrow-column use, Bluesky custom-feed acceptance, and broad ordinary-site authentication remain pending Phase D requirements. Phase D implementation remains unauthorized. Because Technical GO was not achieved, no Phase D detailed design is issued at this gate.

The repository retains the header-only failed-attempt CSV as explicitly invalid evidence. The host procedure is documented in the linked record; use an ordinary, non-elevated PowerShell window and stop after any repeated WebView2 setup timeout rather than retrying without diagnosis.

## Manual measurement output review — 2026-12-06

The user's manual execution was reviewed without launching any additional tests. The requested cold-start CSV exists but contains only its header row; therefore it has zero valid trials, no measurement timestamps, no process-attribution counts, and no normal-close/cleanup records. Its expected summary `phase-c-cold-start-rust.summary.json` is absent. The expected idle CSV and `phase-c-idle4-rust-idle-summary.json` are both absent. The expected active CSV and `phase-c-active4-rust-active-summary.json` are both absent. No alternate `phase-c-*-rust*` output was found in `docs/evidence`.

Consequently none of the three performance thresholds has a valid measured value. They are **PENDING / NOT EVALUABLE**, not threshold failures. No test sequence was repeated. Process cleanup for those unrecorded runs cannot be verified from available artifacts. The header-only cold CSV is retained as invalid-attempt evidence.

The project owner accepted the three successful native resize/narrow/restoration transitions as satisfying Phase C's native geometry behavior. The temporary spike toolbar overlap/clipping is explicitly unresolved and assigned to Phase D1; it is not a passed visual-fit criterion and does not gate Technical GO under this approved adjustment.

**Technical GO remains NO-GO / incomplete solely because the three mandatory performance thresholds lack valid artifacts.** No architecture failure is demonstrated. Since the conditional Technical GO was not achieved, `PHASE_D_DETAILED_DESIGN.md` is not prepared at this review gate. The Phase D UI defect and five previously approved deferred validation activities remain pending.

## Owner-approved conditional closure — 2026-12-06

This section supersedes the previous phase-status and design-preparation language above. The prior measurements and acceptance history are retained without reclassification.

**Phase C: CLOSED — Conditional Technical GO.** By explicit project-owner decision, the demonstrated native multi-WebView architecture, security isolation, profile persistence, authenticated platform compatibility, lifecycle behavior, and fixture stability provide sufficient evidence to proceed to Phase D design. **Full Technical GO has not been achieved.** The measured-result status remains unchanged: the cold-start CSV is header-only and its JSON summary is absent; the idle and active CSVs and summaries are absent. No performance value or threshold pass is inferred from manual execution.

The cold-start, four-view post-settling private-working-set, representative active-CPU, and full comparative Edge requirements are transferred to Phase D6. The original limits and methodology remain intact. They are mandatory for full Technical GO and must pass before final Phase D Product GO. No further Phase C benchmark attempt was made or requested.

The three native resize/narrow/restoration transitions remain accepted. The temporary spike toolbar overlap is an unresolved D1 UI issue and is not a visual-fit pass. All other accepted security, profile, authentication, lifecycle, shutdown, and stability evidence remains as previously recorded.

The Phase D design is available as a review draft: [PHASE_D_DETAILED_DESIGN.md](PHASE_D_DETAILED_DESIGN.md). **No Phase D implementation is authorized.** The design and D1 UI/UX direction must receive explicit approval before implementation begins.
