# F2.2B — Native Menu and Modal Migration

**Status:** implementation complete; owner review pending  
**Baseline:** `d32bd33`  
**Scope:** migrate remaining shell menus and forms to the owner-approved Windows native menu and owned modal WebView patterns. No F3 work.

## Owner-reported overlap regression and correction

The owner reported that Add Column's owned modal could open while the legacy expanded Workspace panel/menu remained visible behind it. The entry-point audit found that migrated modal handlers invoked the owned dialog without first clearing an already-open fallback shell panel. The same stale-panel risk applied to workspace menus, the column menu and Edit Column if a fallback had been left open.

Before any migrated native UI entry, the shell now checks all `.panel` visibility, open column `<details>` menus and the `panel-open` state. If legacy UI is open, it first asks Rust to restore the normal shell/WebView geometry; only after that succeeds does it hide the legacy DOM and clear its state/focus bookkeeping. The native menu or owned dialog is then invoked. A native invocation failure may use the preserved expanded-shell fallback. If the geometry reset itself fails, the flow stops and reports the error without stacking a fallback or a second surface over uncertain native geometry.

The cleanup runs for Add Column, Settings, Profile Manager, Workspace Manager, workspace selection, Edit Column and native column menus. Menu fallback remains available after native menu invocation failure; Add Column, Settings and Workspace Manager fallback panels remain available after their owned-dialog invocation fails. Existing expanded-shell forms and the legacy HTML column menu were retained.

Automated Node regression coverage verifies that visible panels, open column menus and the panel-open class are cleared after a successful native reset; that no reset occurs when no legacy state exists; and that a reset failure leaves the original state intact so callers can stop safely. Native WebView focus, actual Escape/Cancel/X behavior and repeated runtime open/close remain host checks.

## Owner decision and preserved boundaries

The owner accepted the F2.2A Edit Column modal: its content rendered, its appearance was approved, its interaction worked as expected, and the native main toolbar overflow menu worked. That general acceptance does not establish every repeat-open, dismissal, focus, geometry, DPI, monitor, startup, shutdown or security runtime check. The original expanded-shell implementation remains recoverable until this migration receives its own review.

The selected UI patterns remain:

- **Simple commands and selections:** Tauri/Muda native Windows context menus.
- **Forms, management and configuration:** owned native windows containing only bundled local HTML/CSS/JS.
- **Website columns:** retain their existing native WebViews and rectangle during dialog interaction.

RSS is still disabled. No site CSS or script injection, new UI framework or dependency was added. Existing authenticated profiles and personal workspace configuration were not opened or modified during this work.

## Interface inventory

| Interface | Pattern after migration | Recovery/fallback |
|---|---|---|
| Column overflow commands and profile assignment | Native context menu | Existing column `<details>` HTML menu remains in the shell |
| Workspace selection | Native workspace menu opened by the selector | Existing workspace selector/panel code remains available |
| Main toolbar/workspace actions | Native workspace menu | Expanded workspace panel remains available if native invocation fails |
| Add Column | Owned Add Column modal; supports Bluesky, Reddit and generic Website | Existing expanded Add Column form remains in `index.html` |
| Manage Workspaces | Owned modal for switch/create/rename/duplicate/delete | Existing expanded workspace panel remains in the shell |
| Manage Profiles | Owned modal for profile creation and rename | Existing profile selection remains available through native column menus; profile storage is not editable here |
| Application Settings | Owned modal for theme and toolbar visibility | Existing expanded settings form remains in the shell |
| Edit Column | Previously accepted owned modal | Existing expanded edit form remains available |

Workspace creation, selection, duplication, renaming and deletion share the workspace-management modal. Deletion requires a second in-dialog confirmation and does not remove any browser profile. Profile IDs remain stable across rename; deletion is deliberately absent to avoid silently removing session data.

## Modal infrastructure

The common Rust `build_owned_dialog` path now serves Edit Column plus four purpose-specific dialogs. It preserves the successful combined `WebviewWindowBuilder` approach; it does not recreate the earlier visible-window/child-WebView popup experiment.

The builder creates each window asynchronously, assigns the workspace HWND as native owner, centers and clamps it to the current monitor work area using the display scale, creates it hidden and unfocused, denies new windows and permission requests, and accepts only the bundled local application route. The page initializes its data and theme before invoking its ready command. Rust then disables the owner, shows the dialog and gives it focus. The common watchdog closes a dialog that has not become visible within ten seconds and restores the owner. Escape, Cancel and the standard close control close the modal and restore workspace focus. A single atomic modal guard prevents overlapping owned dialogs.

The local dialog document is shared, but each modal window has a separate label and capability. Rust verifies both the active bundled document and the `kind` query against the exact WebView label before accepting commands. Profile listing is limited to Add Column and Profile Manager; profile creation/rename only to Profile Manager; workspace operations only to Workspace Manager; theme and toolbar preferences only to Settings. The existing Edit Column commands remain restricted to its own label. Remote website views receive none of these capabilities.

The profile catalog is versioned local metadata (`browser-profiles.json`) containing stable IDs and display names only. Custom IDs resolve to stable, independent WebView2 profile roots. It does not contain credentials, cookies or tokens. Corrupt catalog recovery is handled without mutating the browser profile directories.

## Verification

### Automated

- Rust regression suite: `cargo test --locked --offline` passed 29 application tests and 1 metrics utility test, including the dialog-label isolation test.
- Node fallback-state suite: `node --test tests/web/shell-overlay.test.cjs` passed all 3 tests.
- `cargo fmt --all -- --check`, `node --check web/app.js`, `web/app-dialog.js`, `web/edit-column-dialog.js`, `web/shell-overlay.js`, and `git diff --check`: PASS on the follow-up tree.
- Follow-up Windows release build: `target/f2_2b_followup_build/release/polydeck-plus.exe`, 14,316,544 bytes; SHA-256 `EA71673595777D608C4992AE28EDD345006D6E7B2767AF1C955B2090048B9818`.
- Native action parsers, local-route checks, workspace/profile validation, profile catalog persistence and remote-content boundary tests are retained. The new dialog-label test ensures the four modal labels remain distinct.

### Native runtime status

**PENDING / INCONCLUSIVE.** One disposable launch attempt did not expose a targetable F2.2B window. Its process ended without a visible window and no diagnosis was established. No repeated speculative launch was made. Therefore this package does not claim that the new Add Column, Workspace, Profile or Settings modals rendered or worked at runtime. No screenshot is supplied because there was no visible F2.2B fixture to capture; no personal feed or authenticated website image was used.

The following remain host-runtime checks: actual rendering/actions for each menu and modal; Save/Cancel and window-close/Escape behavior; initial focus and focus restoration; repeated open/close; persistence after restart; stable website rectangles and reading state; display scaling/monitor edges; startup/shutdown; and profile isolation. Prior owner acceptance of the Edit Column prototype is preserved but does not automatically pass these individual matrix items.

## One-shot owner review procedure

From the repository root, use only a disposable fixture:

```powershell
cargo run --release --locked --offline --target-dir target/f2_2b_followup_build --bin d6_1_runtime_launcher -- target/f2_2b_followup_build/release/polydeck-plus.exe --columns=1
```

If the fixture window appears and is responsive, inspect the native workspace/column menus, then open Add Column, Manage Workspaces, Manage Profiles and Settings one at a time. For each, verify visible content, Escape and X dismissal, focus return, repeated opening, and that website content does not move or reload. Use only fixture websites and disposable profiles; close the fixture normally. If the window fails to appear or becomes unresponsive, stop and retain the launch diagnostics; do not launch repeated builds or touch personal profiles.

## Gate

**F2.2B: implementation candidate; owner review required.** Automated tests and the Windows release build are necessary but not sufficient. Do not start F3 or remove the expanded-shell recovery panels until the migrated interfaces have been reviewed on the normal Windows host. Full Technical GO and Product GO remain outstanding.
