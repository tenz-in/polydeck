# F2.2C — Legacy UI Retirement and Native Interface Stabilization

**Owner decision:** The owner tested the F2.2C release build and confirmed the reported regressions are resolved. F2.2C is **OWNER-ACCEPTED**. This does not change individually unverified native runtime criteria below.

## Runtime report and exact tested revision

The owner-provided screenshots show a Manage Workspaces owned modal with the expanded-shell Workspaces panel still visible behind it, and a separate view where the old panel alone occupies the upper-right area while website content is displaced downward. Those images were reviewed as evidence but were not copied into the repository because they include personal Reddit content.

The tested executable was identified as `target/f2_2b_followup_build/release/polydeck-plus.exe`, SHA-256 `EA71673595777D608C4992AE28EDD345006D6E7B2767AF1C955B2090048B9818`, corresponding to source commit `7798904260c488700daceb224b89a213bd2e169e`. This was not simply an unrecognized build from a different source revision.

## Root-cause findings

### Confirmed in the `7798904` source

1. The workspace selector and workspace overflow button invoked `open_workspace_menu`. Their error handlers explicitly opened the legacy expanded workspace panel. Therefore a native menu invocation failure selected a competing UI implementation. The native menu error itself was discarded, leaving no safe diagnostic that could identify whether menu creation, positioning, or presentation failed.
2. The same migration retained fallback callbacks for Add Column, Settings, and Edit Column. Those callbacks opened shell forms when an owned-dialog invocation failed.
3. The legacy panel implementation changed Rust layout state and expanded the privileged shell surface from its normal 68 logical-pixel height to 470 pixels, moving native website WebViews down. This directly explains the large blank/displaced area whenever that legacy state remained active.
4. `openPanel` awaited the native geometry change before setting its DOM state. The cleanup helper inferred state from visible DOM and invoked a separate asynchronous reset. It did not represent an in-flight transition. This permitted an ordering race between fallback-panel opening/cleanup and an owned modal launch.

The screenshots are consistent with these competing paths. The precise Windows/Tauri error that caused a native workspace menu invocation to fail was not captured by `7798904`; its underlying API failure stage remains **INCONCLUSIVE**. No unsupported claim is made that the asynchronous ordering race was the sole trigger in the photographed run.

## Corrective change and retirement inventory

The current change removes the alternate interface rather than hiding it or adding another synchronization layer:

- Removed legacy workspace manager panel and workspace CRUD form.
- Removed legacy Add Column, Edit Column, and Settings shell forms.
- Removed shell-rendered column `<details>` menus and their action/profile controls.
- Removed `shell-overlay.js`, its cleanup callbacks, and its obsolete Node state tests.
- Removed `set_shell_panel`, `LayoutState.panel_open`, `PANEL_SHELL_HEIGHT`, the generated command permission, and shell-expansion geometry handling.
- Removed the now-unused legacy shell commands `rename_column` and `navigate_column` and their capability grants. The owned Edit Column dialog continues to use its dedicated, validated save command.
- Removed a stale shell-render selector for the retired workspace-delete panel control; the selector would otherwise throw during initial `render()` after the panel DOM was removed.
- Kept the normal shell surface at its fixed toolbar height (68 logical pixels, or 36 when the toolbar is hidden). Menu/modal open, close, and failure paths do not call `apply_layout` or change native website bounds.
- Workspace selection and workspace actions use the native workspace menu. Column actions use the native column menu. Add Column, Edit Column, Workspaces, Profiles, and Settings use their existing purpose-specific owned local dialogs.
- Menu/dialog failures display a brief inline shell notice and record only timestamp, process ID, and an allowlisted UI surface code. Logs are size bounded and contain no URL, title, workspace name, profile path, or website data. Failure never opens a second UI path.
- Existing shell-only capability scoping, exact dialog labels/routes, WebView permission denials, and remote website capability restrictions are unchanged. RSS remains disabled.

## Validation ledger

| Check | Result | Evidence / limitation |
|---|---|---|
| Identify the executable and source used in the owner report | PASS | Process path/hash and repo revision matched `7798904`. |
| Trace workspace menu fallback | PASS — source | Both selector and overflow handlers explicitly opened the old workspace panel on invocation error. The original native error was not retained. |
| Trace modal/panel overlap paths | PASS — source | Legacy callbacks could invoke forms; panel geometry/state was asynchronous and separate from dialog launch. Exact photographed interleaving was not instrumented. |
| Retire expanded shell implementation and geometry | PASS — source | Legacy panel DOM, CSS, JS, state, command, and capability removed. Fixed shell geometry remains. |
| One authoritative menu/modal path | PASS — source | Direct invocations and native menu event dispatch reviewed; no UI fallback code remains. |
| Privacy-safe failure notification/log | PASS — source | Front-end notice, command allowlist, bounded diagnostic log; no sensitive fields accepted. |
| Static legacy-path regression tests | PASS — automated | Four Node tests assert legacy UI removal, exclusive dispatch, failure-notice behavior, and valid static shell selectors. A Rust test covers the diagnostic surface allowlist. These are source regressions, not UI runtime tests. |
| Existing Rust/application regression suite | PASS — automated | `cargo test --locked --offline`: 30 application tests plus 1 metrics utility test. |
| JS syntax, formatting and patch checks | PASS — automated | Shell and modal `node --check`, `cargo fmt --all -- --check`, and `git diff --check` passed. |
| Current Windows release build | PASS — build | `target/f2_2c_review_build/release/polydeck-plus.exe`; 14,291,968 bytes; SHA-256 `D1AB1D9247E3FA167D3C6A209C14D0545849B24B52FA0C04AF08D32C0DE896AE`. This confirms compile/bundle success only. |
| Menu/dialog rendering, actions, dismissal, focus and repeated open/close | PENDING host runtime | Agent runtime has not exposed a targetable disposable window. Source and static tests do not prove native behavior. |
| Website geometry/reading position, startup/shutdown, profile/security regression | PENDING host runtime | No fresh runtime evidence for this build. No owner-backed website/profile window was used. |

## Runtime limitation and review procedure

One correctly isolated launcher attempt used disposable config, profile, RSS-cache, and diagnostics roots. It exited before recording the native-ready marker and produced no stdout/stderr. This provides no evidence about the current menu or dialog runtime. The owner’s open application uses persistent personal website profiles and was not manipulated.

After the release build is available, use this one host check with the disposable fixture launcher (never the normal personal profile):

```powershell
cargo run --release --locked --offline --target-dir target/f2_2c_review_build --bin d6_1_runtime_launcher -- target/f2_2c_review_build/release/polydeck-plus.exe --columns=1
```

In the disposable window: (1) open and dismiss workspace selection, then select a workspace; (2) open Manage Workspaces from the menu and check that the sites do not shift; (3) repeat with Add Column, Profiles, Settings, Edit Column, and a column action menu; (4) try Escape, Cancel, and the window close control, then reopen each; (5) verify focus returns and no shell panel or empty gap appears; (6) close Polydeck normally and confirm its process exits. Do not sign into personal accounts. If the disposable launcher again exits before showing a window, report the diagnostic files under its disposable `diagnostics` root and leave all native runtime rows pending; do not run another speculative launch.

## Gate

The implementation removes the source-level dual UI paths and the code that displaces website columns. The owner has accepted the corrected F2.2C release and confirms the reported regressions are resolved. Individual interaction, geometry, focus, startup/shutdown, profile and security rows remain pending unless separately verified; owner acceptance is not a blanket technical PASS. F2.3 is now authorized. F3 has not started. Full Technical GO and Product GO remain outstanding.
