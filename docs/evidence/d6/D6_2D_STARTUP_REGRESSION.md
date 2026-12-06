# D6.2D Startup Regression Recovery

Date: 2026-12-06  
Baseline: `c41c5e7`  
Comparison commits: `766cddd`, `8b09ca0`, `592de51`

## Decision status

**Startup regression narrowed to the initial shell-WebView creation boundary; the exact failing component is not confirmed.** The owner confirmed `c41c5e7` worked on the normal Windows host. Source comparison shows `766cddd` added `ScrollBarStyle::FluentOverlay` to the first shell WebView's builder. The subsequent popup-readiness changes execute only when opening a popup and are not on the initial setup path. The focused recovery candidate removes `FluentOverlay` from all WebView builders and retains the popup architecture. Removing it did not change the agent-side trace. Since the agent environment also failed to expose the owner-known-good baseline, normal-host startup and menu acceptance remain pending the single paired check below.

No history was rewritten. The comparison checkouts are detached worktrees and the candidate change is an additive commit after `592de51`.

## Commit-by-commit regression isolation

| Commit | Relevant change | Startup-path assessment | Agent-host runtime observation |
|---|---|---|---|
| `c41c5e7` | Owner-confirmed working shell/menu baseline; no `FluentOverlay`; expanded-shell menu implementation | Establishes the working reference. The initial shell child is created through the same `window.add_child` call. | Built to `target/regression/c41c5e7/release/polydeck-plus.exe`; launched once through the disposable one-column launcher. No Polydeck window was returned by the Windows window inventory, the PID was absent at lookup, and stdout/stderr was empty. This conflicts with owner host evidence and identifies an agent-environment limitation, not a baseline failure. |
| `766cddd` | Native popup menus and `FluentOverlay` on shell, website, reader, article and popup WebViews | The shell's `.scroll_bar_style(FluentOverlay)` is a new setting applied during the first `create_shell` call. Popup windows themselves are created only after a menu action. | Built to `target/regression/766cddd/release/polydeck-plus.exe`; launched once with the same disposable one-column launcher. It likewise produced no targetable Polydeck window and had empty output. The agent runtime cannot discriminate this commit from the known-good baseline. |
| `8b09ca0` | Hidden popup until `PageLoadEvent::Finished` and readiness evaluation; initialization watchdog | These handlers are registered inside `open_shell_popup` / `open_settings_popup`; those commands are not invoked during startup. This makes popup readiness an unlikely cause of a pre-menu startup freeze. | Source path inspected. No separate runtime run was made because the agent cannot target the baseline or `766cddd` window. |
| `592de51` | Disposable launcher defaults to one fixture and writes opt-in setup markers | Launcher and diagnostics run only when the explicit test launcher is used. The owner reports the one-column variant also freezes, so reducing fixtures did not fix the host symptom. The last diagnostic boundary alone does not prove the failing operation. | Existing one-column evidence: no error output; stage trace reached `profile-root-ready` before shell child creation, then lacked later markers. A later PID lookup did not find a process. No event-log workaround or additional repeated launch was used. |
| Overlay-free recovery candidate | Removes `FluentOverlay` from all WebView builders, retains popup implementation | Isolates the WebView scrollbar setting while keeping menu changes. | Built and launched once through the same one-view disposable launcher. It also produced no targetable window, empty stdout/stderr, and a last marker of `profile-root-ready`; later PID lookup found no process. Because the baseline behaves the same in this agent environment, this is inconclusive about the normal-host regression and is not evidence against or for the overlay hypothesis. |

The startup implementation at the `create_shell` boundary is otherwise unchanged between `c41c5e7` and `766cddd`: both create the local shell WebView using the existing Tauri child-WebView API. The only WebView-builder option added there is `FluentOverlay`. This is the best-supported component to isolate first, but cannot be claimed as the confirmed cause until the owner-host comparison succeeds.

## Recovery candidate

Removed `ScrollBarStyle::FluentOverlay` from all shell, website, RSS reader, article and native popup builders. This restores the default WebView2 scrollbar behavior and avoids leaving the same unverified setting enabled on later views. The D6.2C native popup architecture, readiness checks, capability restrictions and popup content remain intact for the first comparison. No authentication profile, workspace configuration or security policy was changed.

The exact candidate executable is:

```text
D:\Projekte\Polydeck+\target\regression\recovery-no-overlay\release\polydeck-plus.exe
```

The owner-known-good reference was built from `c41c5e7` at:

```text
D:\Projekte\Polydeck+\target\regression\c41c5e7\release\polydeck-plus.exe
```

The recovery candidate has not yet passed normal-host runtime validation. No release or menu GO is claimed.

## Focused owner-host A/B procedure

This is one paired comparison, uses only newly generated disposable configuration and browser-profile roots, and does not require sign-in. Run each command from the repository root, verify the first window responds, and close it normally before starting the next. Do not use the ordinary Polydeck profile. The launcher prints the fresh disposable paths and does not override `LOCALAPPDATA`.

**A — Confirm the known-good baseline in the current host environment:**

```powershell
cargo run --release --target-dir target/d6_2c_freeze_diag --bin d6_1_runtime_launcher -- target/regression/c41c5e7/release/polydeck-plus.exe --columns=1
```

Confirm a responsive shell and fixture website column. Then open the column overflow menu and a top-bar menu; verify both render and accept a harmless action (Escape to dismiss is sufficient).

**B — Compare the focused recovery candidate:**

```powershell
cargo run --release --target-dir target/d6_2c_freeze_diag --bin d6_1_runtime_launcher -- target/regression/recovery-no-overlay/release/polydeck-plus.exe --columns=1
```

Repeat the same startup and menu checks. A responsive A and B pair localizes the failure to the removed Fluent overlay setting with strong evidence. If A responds and B does not, close B normally and report the launcher's printed diagnostics path; the next recovery is to restore the `c41c5e7` expanded-shell menu implementation, preserving D6.1 link handling, blue palette and resizing code. If A also fails on that host, the candidate comparison is invalidated by an environment/runtime condition and no application regression conclusion should be drawn.

## Verification performed

- `cargo test --locked --offline`: **PASS**, 21 application tests.
- `cargo fmt --all -- --check`: **PASS**.
- `git diff --check`: **PASS**.
- Release build: **PASS**, `polydeck-plus.exe` produced at the candidate path above.
- Normal native window initialization: **PENDING owner-host validation**.
- Popup menu rendering, action, focus and dismissal: **PENDING owner-host validation**.
- No-overlay startup fix: **PENDING owner-host A/B result**.
- Preservation of external browser navigation, resize interaction, unequal width persistence and blue palette: code unchanged; runtime regression **PENDING**.

## Conclusion

The source changes narrow investigation to the initial shell WebView creation path: `FluentOverlay` is the only added shell builder option between the known-good baseline and `766cddd`; the popup readiness hooks are not invoked during startup. However, the owner-known-good baseline, `766cddd`, and the overlay-free candidate all failed to produce targetable windows in this agent environment. The overlay-removal candidate therefore does not establish a working recovery here. The one paired owner-host procedure above is required to determine whether removing `FluentOverlay` restores normal startup and whether the menus still work. If the baseline also fails in that host session, stop and investigate the environment/runtime rather than changing the application again. D6.3 remains blocked.
