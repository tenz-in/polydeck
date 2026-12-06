# D6.3 Integration, Performance and Final QA

**Review gate:** Consolidated D6 review; D7 and Phase E have not started.  
**Build under review:** `target/d6_3_release/release/polydeck-plus.exe`  
**SHA-256:** `D933EF9D72FF6D410EA4F716DA3027E3E82753A7D683B56B1D31642186E78DB0`  
**Environment:** Windows 11 Home 25H2 x64, Intel Core i5-10500H, 16 GB RAM, two 1920×1080 displays at 125% scaling.  
**Scope:** reliability and acceptance verification only; no product features or visual changes were added.

## Decision summary

- **Technical GO: NOT ACHIEVED.** The original D6.3 five-process report was a liveness-check false positive. A separate warm-start attempt exposed variable cleanup: seven four-view closes finished in 1.44–3.04 seconds; attempt 8 logged normal close and Tauri run-exit, yet its root plus 15 WebView2 processes were still reported active at 30 seconds. All original PIDs were absent at a 285.1-second follow-up, but exact natural exit timing and cause remain unknown. Additional one- and two-view idle resource intervals are valid, but their shutdown traces are incomplete; the two-view temporary profile is retained. Seven valid cold starts have an observed median of 8,619 ms, above target, and the ten-launch sample is incomplete. Four-view idle private working set passed at 212,938,752 bytes. Representative active CPU and the full Edge comparison remain pending.
- **Product GO: PENDING / not achieved.** The owner has verified the core Bluesky and Reddit workflows, but custom feeds, restart session persistence and broad ordinary-site authentication remain unverified. This report does not convert those pending criteria into passes.
- **RSS stays disabled for ordinary use.** Its essential reader-isolation, helper packaging/lifecycle and native refresh checks have not been completed.
- The expanded in-shell menus remain the accepted PoC design. Their temporary vertical space use is accepted. Native popup menus and external-site overlay scrollbar exploration remain deferred to Phase F.

These are separate gates: neither core product confirmation nor successful compilation establishes full technical acceptance.

## Integration and lifecycle results

| Check | Result | Evidence and limits |
|---|---|---|
| Disposable launcher uses dedicated roots | PASS (source and launch arguments) | The Rust measurement harness passes separate profile, config, RSS-cache and diagnostics roots. It does not override `LOCALAPPDATA`. It seeds only local fixture workspace data. |
| D6.3 five-process residual report | FALSE POSITIVE (harness) | The old check treated successful `OpenProcess`/`GetProcessTimes` queries as proof that a process was still active. A fresh Toolhelp32 process snapshot contained no matching PID rows at the deadline; the later queryable handles referred to terminated process objects. The harness now requires a fresh active-process row and a matching creation time. This corrects measurement attribution; it does not change application shutdown behavior. |
| Release startup | PASS (seven valid cold starts) | Seven disposable release runs reached four native fixture views. Their valid launch-to-ready times are recorded in [sanitized cold-start results](phase-c-cold-start.csv). Three attempts were invalid for reasons listed in [sanitized failed attempts](phase-c-cold-start-failures.csv). |
| Root window close / Tauri exit | PASS (focused run and delayed warm attempt) | Normal window-close and Tauri run-exit traces were present. In the delayed warm attempt, run-exit was logged 276 ms after close, while the app root process remained in the owned family at the 30-second check. No forced termination was used. |
| WebView2 process-family cleanup | INCONCLUSIVE — variable; one delayed natural exit | The corrected focused release run found the full original PID+creation-time family absent after 1,420 ms. Seven warm trials found cleanup in 1.44–3.04 seconds. Warm attempt 8 reported one app root plus 15 WebView2 processes still active at 30 seconds. Those original process IDs were absent at a follow-up 285.1 seconds after close; exact exit timing per process was not sampled. This is a delayed termination case, not evidence of a permanently orphaned family, but it exceeds the 30-second cleanup observation and blocks a uniform lifecycle PASS. See sanitized [focused shutdown](phase-c-lifecycle-shutdown.json) and [delayed shutdown](phase-c-warm-shutdown-delay.json). No process was terminated. |
| One-view idle run cleanup | INCONCLUSIVE | A 600-second resource interval completed, but normal-close/run-exit traces were not captured. Thirteen family processes were reported at the harness's 30-second deadline. A later snapshot found no original PIDs 115.4 seconds after that timeout snapshot; exact natural exit timing was not measured. |
| Two-view idle run cleanup | INCONCLUSIVE | The 600-second resource interval completed. Shutdown trace contained only startup/setup markers; 14 attributed processes were reported at the 30-second deadline. No post-deadline follow-up was captured. Its disposable profile root is retained; no process was terminated and no persistent profile was touched. |
| Existing-instance/profile-lock behavior | PENDING | No second instance was started while the first process family remained unresolved. No single-instance dependency was added without evidence of duplicate root instances. |
| Failed-initialization cleanup | PENDING | No induced failure was run; avoid creating another WebView2 process family while cleanup is uncertain. |
| Workspace/layout/session persistence after restart | PENDING | No restart persistence check was performed in this validation pass. No personal profile data, cookies, credentials or tokens were read. |
| Navigation, independent scroll, toolbar recovery, narrow mode, DPI and theme matrix | PENDING except prior owner acceptance | Existing owner-verified D4/D6.2 behavior is retained. No new release-build runtime result is claimed for this matrix. |
| Menu architecture | OWNER-ACCEPTED | Owner confirmed ordinary interaction works after D6.2E recovery and accepted the expanded-shell menu approach and its temporary vertical cost. |
| Shell panel open/dismiss | AGENT-VERIFIED (debug window) | A local shell workspace panel rendered and Escape restored the prior content layout; the debug root then closed normally. This is not a release menu-action or profile-management acceptance test. |
| External browser links | OWNER-VERIFIED PASS | Owner previously confirmed external links open in the Windows default browser; retained as D6.2B evidence. |
| RSS | PENDING / DISABLED | No native feed refresh, reader/article transition, helper packaging or lock-release check was repeated. |

### Shutdown diagnosis

The original five-process D6.3 report was a measurement false positive. On Windows, a process handle can remain queryable after process termination when another handle still references the process object. The previous harness used process-handle queries without requiring the PID to remain in a fresh active-process snapshot. The corrected test builds a Toolhelp32 snapshot, matches PID and original creation time, and has a regression unit test for that distinction.

The focused release run supplies a 1,420 ms post-close cleanup observation, and seven warm trials recorded 1,440–3,042 ms. A subsequent warm trial is materially different: normal close was logged, `RunEvent::Exit` followed 276 ms later, but the harness still saw the root executable and 15 WebView2 descendants at its 30-second deadline. At 285.1 seconds after close, none of the original process IDs remained active. The exact natural exit time for each process is unknown because post-deadline sampling was not retained; therefore evidence supports delayed natural termination, not a permanent orphan, and does not establish whether the delay lies in WebView2/profile teardown, process ownership or host behavior. The older Phase C shutdown trials and two-hour fixture soak remain accepted for their own test build and conditions. No process was terminated and no persistent profile was touched. The apparent five-process D6.3 result is withdrawn as a false positive, but this new delayed-exit observation remains a separate unresolved lifecycle concern.

Pinned-source review (Tauri 2.13.0, Wry 0.58.2) found that closing the parent causes Wry's `on_window_close` to clear its native window handle; it does not explicitly remove all child WebViews at that point. The Wry `WindowWrapper` retains its child `WebviewWrapper`s until runtime storage is dropped. Wry's WebView2 `InnerWebView::drop` then calls `ICoreWebView2Controller::Close()` and destroys the child HWND. This is the current RAII ownership path. Polydeck+ does not add a second explicit child-destruction sequence because that could race Wry's own destruction. The event listener retains a cloned Tauri `Window` dispatcher for resize handling, but the pinned Wry dispatcher holds a window ID and event-loop context rather than the `WindowsStore`; source inspection therefore did not establish a direct event-handler/window-store reference cycle. The RSS worker pool is lazy and was not started for these non-RSS fixtures. No outstanding RSS task or independent app worker was found in this run. These source findings narrow candidates but do not explain the long-tail process interval.

Existing-instance behavior and failed-initialization cleanup remain pending; no evidence demonstrates concurrent persistent-profile access or justifies adding a single-instance dependency.

## Performance and comparison

The original thresholds and methodology remain unchanged:

| Measurement | Required workload and threshold | Result |
|---|---|---|
| Cold startup | Ten valid launches; median launch-to-four-view-ready ≤4,000 ms | **PENDING — 7/10 valid.** Observed launch-to-four-view-ready values: 5,791; 7,574; 7,640.3; 8,619; 9,428.2; 9,829.4; 10,110.8 ms. The seven-sample median is 8,619 ms, above target; it is not the required ten-launch result. Three invalid attempts are classified in the sanitized failure file. |
| Warm startup | Ten launches using the same disposable profile/config state | **PENDING — 7/10 completed.** Seven valid warm launch-to-four-view-ready samples had a provisional median of 7,800.9 ms (range 5,211.9–9,709.1 ms). Attempt 8 had delayed process-family cleanup at 30 seconds and stopped the sequence; its startup value is not included. See sanitized [warm-start samples](phase-c-warm-start.csv) and [delayed-cleanup evidence](phase-c-warm-shutdown-delay.json). No warm-start threshold was specified, so this is descriptive only. |
| Idle private working set | One, two and four fixture views; five-minute settle; use `PROCESS_MEMORY_COUNTERS_EX2.PrivateWorkingSetSize`; four-view peak ≤1,200,000,000 bytes | **Four-view PASS; one/two-view measured.** After settling, one view peaked at 163,438,592 bytes, two views at 192,122,880 bytes, and four views at 212,938,752 bytes. Each interval had 61 post-settling samples over 300 seconds. The four-view result passes the 1,200,000,000-byte limit. Metric is `PrivateWorkingSetSize`; raw CSVs with process-attribution details remain local and ignored. Lifecycle is reported separately. Sanitized [one-view](phase-c-idle1-summary.json), [two-view](phase-c-idle2-summary.json), and [four-view](phase-c-idle4-summary.json) summaries are retained. |
| Idle CPU | One, two and four fixture views | **Measurements available; descriptive only.** Mean interval CPU across all logical cores: one view 0.031%, two views 0.128%, four views 0.126%. Maximum individual samples were 0.807%, 1.301%, and 1.796%. This static fixture does not establish active CPU acceptance. |
| Active CPU | Four fixture views, representative 15-minute sequence; mean over final five minutes ≤35% | **PENDING — no valid representative interval.** An earlier 900-second static fixture run yielded 0.751% final-interval mean and 5.076% maximum, but was not representative. A later attempt could not accept the required interactive start confirmation because command stdin was closed; it recorded only 40 seconds and correctly rejected the sample as too short. Neither run satisfies acceptance. See [exploratory summary](phase-c-active4-exploratory.json); raw data remains local. |
| Workspace-switching resources and long-running stability | Approved D6 workload and duration | **PENDING — not run.** |
| Microsoft Edge comparison | Equivalent sites, auth state, hardware, duration, one/two/four views; ordinary tabs and simultaneously visible windows | **PENDING — not run.** No personal Edge profile was inspected or changed. No fixture-only result is substituted for the required equivalent live workload. |

The ten-launch cold-start criterion is incomplete and not passed; the observed seven-sample median is a warning signal, not a formal ten-trial decision. Seven warm-start samples are descriptive and incomplete. Idle resource data covers one, two and four local fixture views. The four-view private-working-set threshold has a complete, attributed 600-second measurement and passes independently of its separately recorded close-trace gap. One/two-view figures are scaling data only. Active fixture runs are exploratory or invalid and do not validate the CPU threshold. No live-site, Edge-comparison, or workspace-switching conclusion is drawn from fixture data.

## Security and dependency review

- `cargo test --locked --offline`: **PASS**, 20 tests passed (19 application tests and one process-attribution regression test); the launcher utility has no unit tests. The passing suite includes shell-origin restrictions, external URL policy, profile grouping, workspace persistence/validation, and RSS DTO/cache validation.
- `cargo fmt --all -- --check`: **PASS**.
- `node --check web/app.js` and `node --check web/settings-popup.js`: **PASS**.
- Current root lockfile advisory scan: **PASS with one warning**, 437 locked crate dependencies, zero reported vulnerabilities, one unmaintained-crate warning for `chrono 0.4.45` (RUSTSEC-2026-0543; no fixed version listed). The scan used repository-local advisory database HEAD `7720381ba9643c278c87f0a39c94c5e129d1522d` (updated 2026-12-05). `cargo audit` exited 0. The local Cargo package-cache lock warning did not prevent scanning.
- Isolated D5 spike lockfile advisory scan: **PASS**, 119 dependencies, no vulnerability or unmaintained findings.
- No dependency pins or production dependency graph changes were made in D6.3.
- Source review and automated tests show that privileged shell commands remain restricted to the bundled local shell route; website views do not receive those capabilities. No remote-page script injection, credential inspection or authentication-data export was performed.
- RSS remains disabled because runtime boundary checks remain pending; source tests alone do not authorize enabling it.

## Build and reproducibility

Current review executable:

`D:\Projekte\Polydeck+\target\d6_3_release\release\polydeck-plus.exe`

Build command:

```powershell
cargo build --release --target-dir target/d6_3_release --locked --offline --bin polydeck-plus --bin phase_c_metrics --bin d6_1_runtime_launcher
```

The benchmark helper can create fresh disposable roots under a caller-selected directory without modifying `LOCALAPPDATA`:

```powershell
$env:PHASE_C_TEST_TEMP_ROOT = 'D:\Projekte\Polydeck+\target\d6_3_measurements\runs'
cargo run --release --target-dir target/d6_3_release --locked --offline --bin phase_c_metrics -- cold-start target/d6_3_release/release/polydeck-plus.exe docs/evidence/d6/phase-c-cold-start.csv
```

It asks the operator to close the exact fixture window with Alt+F4. If a process family fails the 30-second deadline, it reports and retains the disposable roots; do not manually delete a retained root while any associated process may still use it.

## Remaining owner-side checks

Product checks should use the owner's normal Polydeck profiles. No credentials or session data need to be shared, and no account actions should be performed:

1. Verify a Bluesky custom feed and authenticated session persistence after restarting Polydeck.
2. Verify Reddit home/subreddit session persistence after restart.
3. If a safe ordinary-site login is already available, verify its restart persistence.

Remaining technical checks use disposable roots only:

1. Complete ten valid cold-start trials and the warm-start matrix; the current seven-sample cold median is 8,619 ms.
2. Re-run `active4` from a terminal with open stdin, press Enter at its start prompt, and perform representative scrolling, navigation and Back actions across all four local fixture columns for the full 15 minutes.
3. Complete Edge comparison with a separate disposable Edge profile and equivalent controlled content, using ordinary tabs and simultaneously visible windows. Keep the personal Edge profile private.
4. Complete workspace-switch resource sampling and the remaining toolbar, DPI and theme checks.

Idle1 and idle2 have been measured and their sanitized summaries are linked in the performance table. Their shutdown results remain inconclusive. The invalid 40-second active attempt is retained only as a local diagnostic; it is not part of the evidence ledger.

## Gate recommendation

**Technical GO: NO-GO / not achieved.** The earlier five-process result was a harness false positive; the focused four-view close and seven warm closes completed quickly, but later one/two-view and warm-start cases show cleanup traces that are incomplete or delayed. No application lifecycle defect has been isolated, so no correction or architecture migration is justified. The four-view private-working-set threshold passes, and one/two-view scaling has been measured. Full Technical GO remains blocked by incomplete cold-start sampling with an observed seven-sample median above target, missing representative active CPU, variable cleanup evidence, the Edge comparison and other uncompleted matrix checks.

**Product GO: PENDING.** Existing owner-verified Bluesky main/list, Reddit home/subreddit, profile switching, reorder and four-live-column results remain accepted. Custom feeds, session persistence after restart, broad ordinary-site authentication and remaining daily-use checks are still pending.

D6.3B consolidates the lifecycle correction and available measurements. **Product GO remains PENDING**: owner-verified core Bluesky/Reddit workflows are retained, while custom feeds, authentication persistence after restart, broad ordinary-site authentication and remaining product checks are not passed. RSS remains disabled with its native helper/reader lifecycle checks pending. D7 and Phase E have not started and are not authorized by this report.
