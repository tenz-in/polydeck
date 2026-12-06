# D6.3 Integration, Performance and Final QA

**Review gate:** D6.3 review; D7 and Phase E have not started.  
**Build under review:** `target/d6_3_release/release/polydeck-plus.exe`  
**SHA-256:** `D933EF9D72FF6D410EA4F716DA3027E3E82753A7D683B56B1D31642186E78DB0`  
**Environment:** Windows 11 Home 25H2 x64, Intel Core i5-10500H, 16 GB RAM, two 1920×1200 displays at 150% scaling.  
**Scope:** reliability and acceptance verification only; no product features or visual changes were added.

## Decision summary

- **Technical GO: NO-GO / not achieved.** The two disposable release runs reached the expected four-view state and emitted normal Tauri close/exit traces, but the harness still attributed WebView2 descendants to each run at the 30-second cleanup deadline. Performance thresholds were not validly measured. A dependent technical acceptance gate cannot be passed while owned process-family cleanup remains unresolved.
- **Product GO: PENDING / not achieved.** The owner has verified the core Bluesky and Reddit workflows, but custom feeds, restart session persistence and broad ordinary-site authentication remain unverified. This report does not convert those pending criteria into passes.
- **RSS stays disabled for ordinary use.** Its essential reader-isolation, helper packaging/lifecycle and native refresh checks have not been completed.
- The expanded in-shell menus remain the accepted PoC design. Their temporary vertical space use is accepted. Native popup menus and external-site overlay scrollbar exploration remain deferred to Phase F.

These are separate gates: neither core product confirmation nor successful compilation establishes full technical acceptance.

## Integration and lifecycle results

| Check | Result | Evidence and limits |
|---|---|---|
| Disposable launcher uses dedicated roots | PASS (source and launch arguments) | The Rust measurement harness passes separate profile, config, RSS-cache and diagnostics roots. It does not override `LOCALAPPDATA`. It seeds only local fixture workspace data. |
| Release startup | PASS (two disposable launches) | Both runs created the expected release window and recorded `setup-complete native-site-views=4` before the 30-second readiness deadline. No launch-to-ready durations were committed because a valid trial requires verified close and process-family cleanup. |
| Root window close / Tauri exit | PASS (two disposable runs) | Both traces contain `window-close-requested`, `exit-requested` and `run-exit`. The root window disappeared and the root process exited. |
| WebView2 process-family cleanup within 30 seconds | FAIL (two disposable runs) | At the 30-second cutoff, the harness still attributed five WebView2 processes to each run. Raw attribution data showed the root and direct WebView2 child/descendant parent relationships before close; no force termination was attempted. A later process query returned no rows for those PIDs, but the exact natural-exit time and independent attribution could not be established. Treat this as a reproducible cleanup failure at the approved harness deadline, not proof of permanent orphans or a root cause. |
| Existing-instance/profile-lock behavior | PENDING | No second instance was started while the first process family remained unresolved. No single-instance dependency was added without evidence of duplicate root instances. |
| Failed-initialization cleanup | PENDING | No induced failure was run; avoid creating another WebView2 process family while cleanup is uncertain. |
| Workspace/layout/session persistence after restart | PENDING | No restart persistence check was performed in this validation pass. No personal profile data, cookies, credentials or tokens were read. |
| Navigation, independent scroll, toolbar recovery, narrow mode, DPI and theme matrix | PENDING except prior owner acceptance | Existing owner-verified D4/D6.2 behavior is retained. No new release-build runtime result is claimed for this matrix. |
| Menu architecture | OWNER-ACCEPTED | Owner confirmed ordinary interaction works after D6.2E recovery and accepted the expanded-shell menu approach and its temporary vertical cost. |
| Shell panel open/dismiss | AGENT-VERIFIED (debug window) | A local shell workspace panel rendered and Escape restored the prior content layout; the debug root then closed normally. This is not a release menu-action or profile-management acceptance test. |
| External browser links | OWNER-VERIFIED PASS | Owner previously confirmed external links open in the Windows default browser; retained as D6.2B evidence. |
| RSS | PENDING / DISABLED | No native feed refresh, reader/article transition, helper packaging or lock-release check was repeated. |

### Shutdown interpretation

The traces show that Tauri's exit events did run. The remaining issue is specifically the measurement harness's attributable WebView2 descendants still existing at the 30-second deadline. This is enough to fail the current clean-process-family acceptance check, but the available environment did not establish whether those workers were orphaned, had delayed normal teardown or were inaccessible to the later process query. No production lifecycle fix is justified by this evidence alone; capture a normal-host process tree and exit timing before changing architecture.

The harness now retains diagnostics on failed cleanup and never force-terminates. It keeps the associated disposable roots rather than deleting profile data that could still be locked. Further launches were stopped to avoid adding process families while this remains unresolved. The two failure records are sanitized in the repository; raw PID-level logs remain in ignored `target/d6_3_measurements/` for local diagnosis.

## Performance and comparison

The original thresholds and methodology remain unchanged:

| Measurement | Required workload and threshold | Result |
|---|---|---|
| Cold startup | Ten valid launches; median launch-to-four-view-ready ≤4,000 ms | **PENDING — no valid samples.** Two attempts reached four-view setup but were invalidated by cleanup failure. The raw result CSV contains only its header; both invalid trials are listed in [sanitized failed-trial evidence](phase-c-cold-start-failures.csv). No median is reported. |
| Warm startup | Ten launches using the same disposable profile/config state | **PENDING — not run.** |
| Idle private working set | One, two and four fixture views; five-minute settle; use `PROCESS_MEMORY_COUNTERS_EX2.PrivateWorkingSetSize`; four-view peak ≤1,200,000,000 bytes | **PENDING — not run.** Private bytes and total working set are separate harness columns and are not substitutes. |
| Idle CPU | One, two and four fixture views | **PENDING — not run.** |
| Active CPU | Four fixture views, representative 15-minute sequence; mean over final five minutes ≤35% | **PENDING — not run.** |
| Workspace-switching resources and long-running stability | Approved D6 workload and duration | **PENDING — not run.** |
| Microsoft Edge comparison | Equivalent sites, auth state, hardware, duration, one/two/four views; ordinary tabs and simultaneously visible windows | **PENDING — not run.** No personal Edge profile was inspected or changed. No fixture-only result is substituted for the required equivalent live workload. |

There are no valid benchmark measurements to compare against a threshold. Missing samples are not evidence of a pass or a threshold failure.

## Security and dependency review

- `cargo test --locked --offline`: **PASS**, 19 application tests passed; the two utility binaries currently contain zero unit tests. The passing suite includes shell-origin restrictions, external URL policy, profile grouping, workspace persistence/validation, and RSS DTO/cache validation.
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

After the root and WebView2 cleanup timing is understood on the host, the existing helper modes for the rest of the matrix are:

```powershell
cargo run --release --target-dir target/d6_3_release --locked --offline --bin phase_c_metrics -- warm-start target/d6_3_release/release/polydeck-plus.exe docs/evidence/d6/phase-c-warm-start.csv
cargo run --release --target-dir target/d6_3_release --locked --offline --bin phase_c_metrics -- idle1 target/d6_3_release/release/polydeck-plus.exe docs/evidence/d6/phase-c-idle1.csv
cargo run --release --target-dir target/d6_3_release --locked --offline --bin phase_c_metrics -- idle2 target/d6_3_release/release/polydeck-plus.exe docs/evidence/d6/phase-c-idle2.csv
cargo run --release --target-dir target/d6_3_release --locked --offline --bin phase_c_metrics -- idle4 target/d6_3_release/release/polydeck-plus.exe docs/evidence/d6/phase-c-idle4.csv
cargo run --release --target-dir target/d6_3_release --locked --offline --bin phase_c_metrics -- active4 target/d6_3_release/release/polydeck-plus.exe docs/evidence/d6/phase-c-active4.csv
```

The idle runs last 600 seconds each; the active run lasts 900 seconds and prompts for the controlled interaction sequence. `idle4` evaluates the private-working-set threshold; `active4` evaluates final-five-minute CPU. One- and two-view runs establish scaling data and do not have the four-view threshold applied.

## Owner-side checks needed to close D6.3

Use the current executable above and only disposable workspace/profile/config roots for automated checks. Do not sign into accounts for this technical lifecycle pass or inspect cookies/tokens.

1. Start the app normally; note its root PID and the WebView2 children launched by it. Open and close the expanded workspace, column, profile and Add Column panels; try a safe navigation/menu action, Escape, outside click and focus return. Verify the layout restores.
2. Close with Alt+F4. Record when the root PID exits and when only that app's WebView2 family exits. Do not terminate unrelated Edge/WebView2 processes. Repeat one launch/close and report whether a second root instance can access the same disposable profile concurrently.
3. With disposable fixtures, run the cold-start command for ten valid samples, then warm-start. Run `idle1`, `idle2`, `idle4` for the configured 600-second interval and `active4` for 900 seconds, following its prompted interaction sequence. Keep the raw CSV and JSON summaries; report initialization or cleanup failures separately. Avoid personal profiles.
4. Exercise workspace and unequal-width layout persistence, toolbar hide/restore including `Ctrl+Shift+B`, window resize/narrow transitions, and Light/Dark/System at the normal display scale. Record pending items without screenshots of authenticated feeds.
5. Only after process-family cleanup is established, perform the approved Edge comparison with equivalent controlled content/auth state and both ordinary-tab and simultaneously visible-window arrangements. Record hardware, Edge/WebView2 versions, view count and active duration for each run.

## Gate recommendation

**Technical GO: NO-GO / pending closure.** The current process-family cleanup deadline test fails, and all performance thresholds plus the Edge comparison remain pending. Diagnose the normal-host shutdown timing and then complete only the missing measurements; do not migrate architecture or change dependencies without confirming failure cause.

**Product GO: PENDING.** Existing owner-verified Bluesky main/list, Reddit home/subreddit, profile switching, reorder and four-live-column results remain accepted. Custom feeds, session persistence after restart, broad ordinary-site authentication and remaining daily-use checks are still pending.

D6.3 is stopped at its review gate. D7 and Phase E are not authorized by this report.
