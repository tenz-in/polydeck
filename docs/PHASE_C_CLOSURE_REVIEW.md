# Polydeck+ Phase C Closure Review

**Status:** Closure review prepared; original Technical GO criteria are not yet satisfied.

**Evidence date:** 2026-12-05

**Baseline:** `58c9bd0`
**Scope:** Windows desktop technical spikes only. This review does not change the approved Phase C or Phase D acceptance criteria.

## Decision summary

The evidence continues to support Rust, Tauri 2.13.0, and native WebView2 as a feasible architecture. No architecture fallback trigger has been demonstrated. The four-view fixture, profile-sharing tests, prior lifecycle soak, corrected shutdown matrix, and real authenticated Bluesky/Reddit restart check provide meaningful evidence.

**Technical GO under the original approved criteria: NO-GO / incomplete.** Direct external-origin cross-profile isolation, correct four-view private-working-set measurement, the cold-start threshold, representative active CPU, and remaining geometry/focus checks are not validated. These are evidence gaps; they are not demonstrated architectural failures.

**Product GO: PENDING.** The core authenticated feeds have been observed, but the approved usability, custom-feed, community, ordinary-site authentication, and narrow-layout acceptance work is not complete.

The proposed scope change in this report is for review only. No approved acceptance criterion is changed here. A Phase D design is not attached because the direct external-origin profile isolation test remains an essential security validation blocker and the proposed D1–D7 decomposition is not present in the approved repository documents.

## Evidence ledger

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
