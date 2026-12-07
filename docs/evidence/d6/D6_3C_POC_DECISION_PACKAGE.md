# D6.3C PoC Decision Package

**Prepared for:** D7 review, not D7 execution  
**Status:** D6.3C review gate; no D7 or Phase E work has started  
**Baseline:** commit `76c12d3`  
**Current Windows build:** `target/d6_3_release/release/polydeck-plus.exe`  
**SHA-256:** `D933EF9D72FF6D410EA4F716DA3027E3E82753A7D683B56B1D31642186E78DB0`

## Decision summary

- **Full Technical GO: NOT ACHIEVED.** The four-view idle private-working-set threshold passes. The available cold-start result does not meet the 4-second target: 7 valid samples have an observed median of 8,619 ms, and the ten-sample result remains incomplete. A warm-start sample is also incomplete. One run exceeded the 30-second process-family cleanup observation, and the cause and exact natural exit time are unknown. Representative active CPU, workspace-switch resources, Edge comparison, and duplicate-instance/profile-conflict behavior are pending.
- **Product GO: PENDING.** The owner-verified Bluesky and Reddit workflows and multi-column behavior remain accepted. Bluesky custom feeds and post-restart authentication, Reddit post-restart authentication, and ordinary-site authentication remain pending owner verification.
- **Conditional progression to Windows product development: NOT RECOMMENDED YET.** Startup is a core usability target and has not been met; shutdown has a long-tail observation without an established cause. The missing active CPU and Edge comparison alone could be treated as noncritical in a later owner-approved scope, but these two core technical findings make a conditional transition premature under the current baseline. The owner may separately decide to accept these risks or amend the thresholds. Such a decision would not turn incomplete criteria into a Full Technical GO.
- **RSS remains disabled.** No additional RSS development or validation is proposed in this package.

## Verified technical results

| Area | Result | Evidence and boundary |
|---|---|---|
| Process attribution | PASS (harness correction) | Cleanup now requires an active Toolhelp32 process snapshot and matching PID/creation time; a regression test distinguishes terminated process objects from active processes. This fixes the earlier false-positive report, not application lifecycle behavior. |
| Four-view idle memory | PASS | After 300 seconds settling and 300 seconds sampling, peak `PROCESS_MEMORY_COUNTERS_EX2.PrivateWorkingSetSize` was 212,938,752 bytes, below 1,200,000,000 bytes. This is private working set, not private bytes or total working set. |
| One/two-view idle scaling | MEASURED; cleanup INCONCLUSIVE | One view: 163,438,592-byte private-working-set peak; 0.031% mean idle CPU. Two views: 192,122,880 bytes; 0.128% mean idle CPU. Four-view idle CPU mean was 0.126%. These are local controlled fixture measurements. |
| Cold startup | NOT MET / incomplete sample | Seven valid launch-to-four-native-view-ready samples: 5,791; 7,574; 7,640.3; 8,619; 9,428.2; 9,829.4; 10,110.8 ms. Median: 8,619 ms. The ≤4,000 ms target is not met by the available result. Three more observations cannot make a ten-value median pass: even if all three were below four seconds, the middle pair would still be existing values 7,574 and 7,640.3 ms. No threshold relaxation is proposed. |
| Warm startup | PENDING / incomplete | Seven of ten completed samples; provisional median 7,800.9 ms (range 5,211.9–9,709.1 ms). No approved numeric warm-start threshold exists. The eighth attempt showed delayed cleanup, so remaining trials are not repeated in this bounded package. |
| Active CPU | PENDING | An earlier static-fixture run produced 0.751% mean in its final five minutes, but it was not representative browsing. A later attempt failed to receive interactive stdin, recorded only 40 seconds and was rejected by the harness. It is not a valid acceptance measurement. |
| Shutdown and WebView2 family | INCONCLUSIVE; long tail observed | A focused four-view release close completed in 1,420 ms; seven warm closes completed in 1,440–3,042 ms. Warm attempt 8 had close and `RunEvent::Exit` traces, but the root plus 15 WebView2 processes remained active at 30 seconds. Original PIDs were absent by the 285.1-second follow-up; exact per-process exit time was not captured. One-view idle follow-up found its original PIDs absent 115.4 seconds after the 30-second timeout snapshot, without a close trace. The two-view idle run reported 14 processes at its deadline and had no follow-up. No forced termination occurred. These observations do not prove a permanent orphan or identify an application defect. |
| Workspace switching / duplicate instances | PENDING | No comparable process-family resource profile or simultaneous same-disposable-profile test was executed. The production application has no demonstrated single-instance guard; this source fact alone does not demonstrate a profile conflict. |
| Edge comparison | PENDING | No ordinary-tab or simultaneously visible Edge-window comparison was run. No personal Edge profile was used for benchmark evidence. |
| Automated and source checks | PASS | `cargo test --locked --offline`: 20 tests passed; `cargo fmt --all -- --check` and `node --check` for `web/app.js` and `web/settings-popup.js` passed. Existing shell-only capability tests remain green. |
| Advisory baseline | PASS WITH WARNING (prior D6.3 audit) | Root lockfile: 437 packages, no vulnerability findings; one unmaintained `chrono 0.4.45` advisory with no fixed version listed. No dependency changes were made for D6.3C. |

Full measurements and limitations are in [D6.3 integration, performance and QA](D6_3_INTEGRATION_PERFORMANCE_QA.md), the [acceptance ledger](ACCEPTANCE_LEDGER.md), and the linked sanitized summaries there.

## Owner-verified product results

The owner verified the following on an ordinary Windows host:

- Bluesky main feed and a Bluesky list.
- Reddit personalized home feed and a subreddit.
- Column reordering, browser-profile creation/switching, and four simultaneous live website columns.
- The blue palette, external links opening in the default browser, interactive unequal-width divider resizing, and persistence of unequal widths.
- Ordinary application interaction after D6.2E recovery; expanded-shell menus are accepted with their temporary vertical-space cost.

These results do not establish the remaining product requirements. **Pending owner checks:** Bluesky custom feeds and Bluesky login persistence after restart; Reddit login persistence after restart; ordinary website login persistence where available. No credentials, cookies, tokens, or personal browser storage were inspected. No personal-feed screenshots were published.

## Startup source and timing review

In [`src/main.rs`](../../../src/main.rs#L2008), startup reads and validates local workspace JSON before creating the Tauri runtime. The Tauri setup closure then creates the native window, creates the privileged shell WebView, and calls `create_column_view` for each saved column in a synchronous `for` loop ([setup sequence](../../../src/main.rs#L2106)). Initial native website WebViews are therefore created sequentially in the current implementation.

The benchmark marks four-view readiness after the setup-complete diagnostic and geometry application. It does not wait for remote website DOM readiness or first contentful paint. The seven valid fixture launch timings all exceed four seconds, but no per-stage timestamps isolate JSON loading, shell creation, WebView2 environment/profile initialization, each child view, or geometry application. Therefore, sequential native view creation is a measured optimization opportunity, not a proven sole bottleneck. No concurrency, ownership redesign, or application code change is proposed during D6.3C.

**Phase F optimization opportunity:** add low-overhead timestamps around those startup stages, separate native-view-ready from page-content-ready, and profile disposable local fixtures before considering changes. Any parallel view creation must be justified by stage measurements and preserve the current Rust-owned geometry, security, profile, and shutdown boundaries.

## Outstanding criteria and risks

1. Cold startup misses its ≤4,000 ms target in the observed seven-sample result; the ten-trial sample is incomplete, but the available values already preclude a passing ten-value median.
2. Shutdown is usually quick in observed runs, but one warm close exceeded the 30-second observation and later follow-ups did not preserve enough PID+creation-time data to establish exact natural exit times.
3. Representative active CPU, workspace-switch resource behavior, and the full comparison against ordinary Edge tabs and simultaneously visible Edge windows remain pending.
4. Duplicate-instance behavior and simultaneous profile-lock behavior are not validated.
5. Product acceptance remains incomplete for custom feeds and login persistence. RSS is disabled pending its essential security/lifecycle validation.
6. Existing advisory scan contains one unmaintained-crate warning; it is not a known vulnerability finding.

No lifecycle fix, single-instance dependency, architecture migration, or additional benchmark infrastructure is justified by current evidence.

## Phase F priorities

1. **Compact menus** — replace the accepted expanded-shell panels only after a focused native stacking/readiness fix can be demonstrated without startup regressions.
2. **Startup and shutdown observability** — instrument and diagnose the existing >4-second startup and rare delayed WebView2 family exit before optimizing or changing ownership.
3. **Scrollbar refinement** — revisit only if a documented stable WebView2 host option preserves accessibility; never inject styles into third-party sites.
4. **Reading position and ad/tracker blocking** — owner-requested backlog items #2 and #1, each requiring a separate reviewed scope.
5. **Additional columns and horizontal overflow** — defer until a product need expands beyond the current four-column limit; if overflow is added, consider the approved Alt+mouse-wheel behavior.

RSS, Android and browser-extension work are not Phase F priorities in this decision package. Existing website interactive controls remain available; no dedicated posting features are introduced.

## Bounded owner procedure for pending interactive checks

Use the current release build and disposable configuration/profile roots only. Do not use or inspect the personal Edge profile, and do not share credentials or session data.

1. **Active CPU:** from an interactive PowerShell terminal at the repository root, set `PHASE_C_TEST_TEMP_ROOT` to a new disposable folder under `$env:TEMP`; keep terminal stdin open and run:

   ```powershell
   $env:PHASE_C_TEST_TEMP_ROOT = Join-Path $env:TEMP 'Polydeck-D6.3C-active4'
   cargo run --release --target-dir target/d6_3_release --locked --offline --bin phase_c_metrics -- active4 target/d6_3_release/release/polydeck-plus.exe target/d6_3_measurements/phase-c-active4-owner.csv
   ```

   Press Enter at the start prompt, use the four local fixture views with representative scroll/navigation/Back actions throughout all 15 minutes, then close only that fixture window with Alt+F4 when requested. Preserve the failed run root if cleanup times out; never force-kill WebView2 processes.
2. **Warm/cold observations:** no further cold launch is recommended for D6.3C because the seven valid values already make the ten-sample median mathematically unable to meet 4,000 ms. If a full record is still desired, the cold helper resumes the existing CSV and adds valid launches until ten; keep its terminal interactive and close only the fixture window when prompted. The warm helper does **not** resume: it creates a new disposable profile and always starts a fresh ten-trial batch. With no warm threshold and one prior 30-second cleanup overrun, a new batch is not justified in this bounded package. Stop and retain any root if a process-family deadline fails. No credentials are needed.
3. **Workspace switching and duplicate instance:** use two disposable workspaces/profiles and verify configuration isolation; for the duplicate-instance test, launch two windows against the same disposable profile root only, observe behavior, then close both normally. Do not run this against the owner's normal profiles.
4. **Edge comparison:** use a disposable Edge profile, identical controlled content, equivalent authentication state (prefer no sign-in for this resource-only comparison), same machine, resolution and durations. Measure ordinary tabs and then simultaneously visible windows. If an authenticated comparison is needed, the owner signs in manually in both test environments; no tokens or cookies are copied or inspected.
5. **Product acceptance:** owner verifies Bluesky custom feeds, Bluesky/Reddit login persistence after a normal restart, and a safe ordinary-site login where available. No account actions beyond reading/navigation.

These are follow-up procedures, not results. Each stays **PENDING** until evidence is returned and recorded.

## Gate recommendation

**Full Technical GO: NO-GO / not achieved.** The four-view idle memory criterion passes, while cold startup has not met target and lifecycle cleanup remains inconclusive. The outstanding active CPU, Edge, workspace-switch, and duplicate-instance checks also prevent full Technical GO.

**Product GO: PENDING.** Core owner-verified feeds and four-column behavior are accepted, but custom feeds and authentication persistence are not yet verified.

**Conditional progression:** hold for a bounded owner decision after startup and lifecycle risks are reviewed. A limited Windows-only development authorization could be considered separately if the owner accepts the measured startup miss and uncertain long-tail termination, but that would not constitute Full Technical GO or Product GO. The recommendation here is not to grant that transition implicitly.

This package prepares the decision record only. D7 and Phase E remain unstarted and require explicit approval.

## Supersession note

The D6.3C recommendation above reflected the evidence and decision framing at that review gate. The subsequent [D7 conditional closure proposal](../../D7_CONDITIONAL_POC_CLOSURE.md) recommends conditional progression into a bounded Windows-only Phase F, subject to explicit owner approval. This later strategic recommendation does not change any D6 evidence or convert Full Technical GO or Product GO to PASS.
