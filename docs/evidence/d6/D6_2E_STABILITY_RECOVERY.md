# D6.2E Stability Recovery

**Status:** Recovery candidate prepared; host interaction and lifecycle checks remain pending.

**Baseline:** Owner-confirmed working commit `c41c5e7`.
**Scope:** Restore the prior expanded shell-panel menu path and record process-lifecycle evidence. No new product feature or architecture experiment is included.

## Owner observations

The owner reported seeing 16 Polydeck-related processes in Windows Task Manager while no Polydeck window was visible. After manually terminating the remaining Polydeck process family, the owner reported that startup worked again and the application no longer froze. Menus remained unusable and general interaction was still impaired. These observations are retained as reported; the process count alone does not establish whether the entries were root application instances or owned WebView2 subprocesses. The underlying startup or shutdown cause is **not conclusively identified**.

## Targeted recovery

`c41c5e7` is the selected source baseline because the owner had successfully used it with four live website columns, external links, divider resizing, persistent unequal widths and the approved blue palette. The recovery change restores only the shell-menu-related implementation files from that baseline: command registration/capability, shell controller, shell HTML/CSS/JS and shell panel geometry. The three D6.2 native shell-menu popup assets are removed. This is not a repository rollback: workspace, profile, navigation, resizing, external-link, toolbar recovery, blue branding, RSS gating and other post-baseline work remain in the current tree.

Workspace, column, profile and Add Column interactions again use the shell's existing expandable in-window panels. Source review found that the panel CSS expanded to 470 px while the Rust-owned shell WebView remained at 68 px; the `panel_open` state had not changed the native surface geometry. The corrective change now expands the native shell rectangle to the panel height and moves the still-live website surfaces below it for the duration of the panel. This gives the panel its own native surface area and avoids covering it with sibling views while keeping site content visible in the remaining window area. Closing the panel restores the normal content geometry. If the geometry change fails, the previous panel state/layout is restored best-effort. The D6.1 compact Settings window remains unchanged; it is distinct from the D6.2 shell-menu popup implementation. Native popup menus and overlay scrollbar refinement are deferred to Phase F.

## Regression isolation findings

- `766cddd` introduced owned native windows for shell menu surfaces after identifying native surface stacking. D6.2C then added readiness synchronization after the owner reported blank popup content. The owner subsequently reported unusable menus.
- The menu path selected for recovery is the expanded shell-panel path present in `c41c5e7`, with its native geometry/visibility integration completed in this recovery because the prior panel-open command only changed a state flag and CSS class.
- Earlier agent-side startup comparisons of the baseline and later candidates did not expose a targetable window, so they did not establish which change caused startup trouble. The owner later reported recovery after clearing an existing Polydeck process family, but that still does not identify whether the original failure was a stale process, popup lifecycle, WebView2 initialization, or another host-specific condition.
- The later FluentOverlay setting was removed in the prior `6aba0e6` candidate. Its relationship to owner-observed startup behavior remains unproven. It is not being changed again here.
- No Windows security prompt, personal browser profile, or unrelated WebView2 process was inspected or manipulated during this recovery work.

## Process lifecycle review

Source inspection shows that the main Tauri window owns the native column WebViews through the approved `native_views.rs` compatibility boundary. Closing/replacing a column calls the explicit child-WebView close path. There is no detached process launched per website column. The RSS DNS helper is a separate explicit helper mode; RSS is gated off for ordinary use, but packaged helper lifecycle remains a D6 pending item. The application records optional diagnostic `startup`, `ExitRequested`, and `Exit` markers when an explicit diagnostics root is supplied.

This source review does not prove native process-family cleanup. The user observation of a 16-process family without a visible window is a genuine lifecycle concern, but it cannot distinguish a lingering root Polydeck process from normal WebView2 child processes or orphaned processes. A single-instance mechanism is **not added** because duplicate root application instances have not been demonstrated; adding one would not explain or safely clean up WebView2 children and could mask the actual issue.

The following host checks remain **PENDING** on the recovery build:

1. Launch with the disposable launcher and explicitly disposable config/profile/cache/diagnostic roots; verify the reported roots before launch and leave `LOCALAPPDATA` untouched.
2. Open the expanded workspace, Add Column, column overflow and profile controls; exercise a non-destructive menu action, Escape/outside dismissal, focus return, and close the app normally.
3. Confirm the root PID exits, then attribute any remaining `msedgewebview2.exe` processes by parent PID/command line and wait for the owned process family to exit. Do not terminate unrelated browser processes.
4. Repeat normal launch/close once; test a second Polydeck launch only to establish whether it is rejected, opened as a second instance, or safely reuses the existing app. Before live profile use, verify that concurrent processes cannot corrupt or conflict over persistent profile ownership.
5. Cause a disposable initialization failure and confirm the app exits and releases only the disposable profile locks.

No forced termination is used as an application shutdown fix. If the host shows a persistent root process after normal close, capture the diagnostic lifecycle log and process parent tree before any cleanup, then investigate that specific evidence.

## Verification results

| Check | Result | Evidence |
|---|---|---|
| Expanded shell-menu path restored and native panel geometry connected | PASS (source) / PENDING (host) | Rust expands the shell WebView to the existing 470 px panel height and shifts live website views below it while a panel is visible, then restores normal geometry on close. Native rendering and live-state retention still require host confirmation. |
| Formatting | PASS | `cargo fmt --all -- --check` succeeded. |
| Automated regression suite | PASS | `cargo test --locked --offline`: 19 passed, 0 failed; two utility binaries contain no unit tests. |
| Windows release build | PASS (compile) | `target/d6_2e_recovery/release/polydeck-plus.exe`; compilation does not establish startup or interaction behavior. |
| Application startup on ordinary host | PENDING | Agent environment has not reliably exposed a targetable native window. Owner's earlier post-cleanup startup observation predates this recovery build. |
| Menus render and actions work on recovery build | PENDING | Requires owner/ordinary-host interaction; source restoration is not runtime proof. |
| Normal root-process shutdown and owned WebView2 family cleanup | PENDING | No fresh attributable host process-family trace. |
| Existing-instance behavior/profile conflict prevention | PENDING | Duplicate root instances have not been demonstrated. |
| Failed-initialization cleanup | PENDING | Source review only; host runtime proof required. |
| RSS | PENDING / disabled | Existing gating retained. |

## Decision and gate

The recovery is a **targeted source correction**, not an assertion that startup or menus are now runtime-validated. The 16-process observation is documented without assigning a cause. D6.2E remains open until the owner confirms that ordinary application interaction works on the recovery build and the key host lifecycle checks can be performed. **Do not begin D6.3** before that confirmation. Product GO and full Technical GO remain unclaimed.
