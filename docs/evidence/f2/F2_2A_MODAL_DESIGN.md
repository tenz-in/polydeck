# F2.2A — Compact Menus and Edit Column Modal

**Baseline:** `86075ce`  
**Scope:** one Edit Column modal and the main workspace overflow menu. Other form migration is not included.

**Subsequent owner decision:** F2.2A is accepted. The owner confirmed the Edit Column modal renders correctly, its appearance is approved, its interaction works as expected, and the native main toolbar overflow menu works. This acceptance does not imply individual repeat-open, DPI, monitor, geometry, startup/shutdown, focus-restoration or other untested criteria are passed. F2.2B migration evidence is recorded separately in [F2.2B native menus and modals](F2_2B_NATIVE_MENUS_AND_MODALS.md); expanded-shell fallbacks remain until that gate is reviewed.

## Architecture decision

| Option | Fit for Polydeck+ | Decision |
|---|---|---|
| Win32 dialog/control APIs without a WebView | Reliable native modality and stacking; would require hand-written Win32 control creation, input routing, theme drawing, accessibility and validation presentation. The application already uses Tauri controls for its shell. | Not selected for this compact package; disproportionate native UI code and visual/accessibility maintenance. |
| Tauri `WebviewWindowBuilder` with bundled local HTML | One builder creates the top-level window and its WebView together; supports initial hidden state, native owner HWND, local navigation filtering, denied popups/permissions, and a page-load lifecycle. It reuses the existing shell CSS tokens without adding a framework or dependency. | Selected for the representative Edit Column form, subject to owner runtime review. |
| Tauri `WindowBuilder` followed by `add_child` | Permits explicit native owner and child placement, but repeats the prior two-stage popup ordering that exposed a blank window before child content initialized. | Rejected for this form because of the documented D6.2C blank-popup race. |
| Native OS menu for simple commands | `Window::popup_menu_at` is already owner-verified and does not create a WebView or change workspace geometry. | Retained for menus; main workspace overflow now uses the same native menu mechanism. |

Pinned Tauri 2.13.0 explicitly documents a Windows deadlock when creating a window from a synchronous command or event handler, and recommends an async command or separate thread. The creation entry point is therefore an `async` Tauri command. The dialog is created hidden and unfocused, and the bundled document fetches its DTO, initializes theme and controls, focuses the title field, and calls the readiness command before Rust disables the owner and shows the dialog. The prior regression was caused by showing a visible native window before attaching/loading its child document; this implementation uses the combined `WebviewWindowBuilder` and does not show the window until document initialization completes. This distinction is source-based; host reliability remains a runtime acceptance item. [Tauri 2.13 `WebviewWindowBuilder`](https://docs.rs/tauri/2.13.0/tauri/webview/struct.WebviewWindowBuilder.html), [Tauri 2.13 `WindowBuilder`](https://docs.rs/tauri/2.13.0/tauri/window/struct.WindowBuilder.html).

Windows native ownership uses the root workspace HWND through Tauri's pinned `owner_raw` builder API. The fixed-size window is centered on the owner's current monitor and clamped to its work area. Native ownership keeps it above the workspace, hides it when the owner is minimized, and associates its lifetime with the owner. Rust disables the owner only after readiness; closing, cancellation, initialization timeout, or failure restores owner availability. Standard OS close is retained.

## Edit Column behavior

- Fields: column title and website URL; Save Changes and Cancel.
- Initial focus: title field after the form DTO is loaded.
- Escape and Cancel leave title, URL and native website view unchanged.
- Save reuses Rust title and URL validation. An unchanged URL does not navigate/reload the site view. A changed URL navigates only the selected native WebView, then updates the workspace snapshot.
- The shell's existing expanded form remains a fallback for creation errors and a readiness timeout. It is not removed in this package.
- The modal uses only bundled HTML/CSS/JS, a strict local route, CSP `self` assets, no new-window handler that denies, and a permission handler that denies.
- Its separate capability exposes only DTO read, readiness, save and close commands to the exact `app-dialog-edit-column` WebView label. It receives no shell capability, filesystem access, URL-opening command or profile data. External website WebViews receive no new capability.
- The main shell receives a saved layout snapshot through a targeted event. The modal cannot receive remote article content or use a remote navigation route.
- The dialog uses the same blue accent and Light/Dark/System theme tokens. The form has no backdrop layer; native ownership and disabled-owner modality provide interaction control without an extra overlay surface.

## Main workspace overflow

The three-dot workspace control invokes the already validated native Tauri/Muda menu. It contains Manage Workspaces, Add a Column, Equalize Widths, Restore Recently Closed Column. These actions return only through an allowlisted Rust menu ID to the exact `shell` WebView. They do not call `set_shell_panel` and do not move website views. Complex workspace management and Add Column currently remain on the existing expanded shell forms; migration is deferred until the Edit Column modal review.

## Validation ledger

| Check | Result | Evidence |
|---|---|---|
| Tauri dependency/API and Windows creation deadlock guidance | PASS — pinned source/docs review | Tauri 2.13.0 docs and local registry source. |
| Exact local dialog route and shell/dialog capability partition | PASS — source/config and tests | Route unit test; exact `app-dialog-edit-column` capability; remote site capability unchanged. |
| Native toolbar action allowlist | PASS — automated | Strict action parser tests; menu event targets only `shell`. |
| App regression suite | PASS — automated | `cargo test --locked --offline`: 25 application tests and 1 metrics test. |
| JS syntax | PASS — automated | `node --check web/app.js` and `node --check web/edit-column-dialog.js`. |
| Windows release build | PASS | `target/f2_2a_build/release/polydeck-plus.exe`; Tauri capability/config validation completed during the locked offline build. |
| Release build and bundled resource paths | PENDING | Build is in progress; runtime document loading must be checked in the produced executable. |
| Repeated dialog open/close, content, title focus, Escape, Save/Cancel, focus return | PENDING — runtime blocked | The disposable launcher started PID 36232, but the process exited before a window was exposed. App stdout/stderr is empty and `shutdown-lifecycle.log` contains only the startup marker. No dialog interaction was attempted. |
| Main native overflow placement/action and unchanged workspace geometry | PENDING — runtime blocked | Same no-window launch result; no toolbar interaction was attempted. |
| Window/monitor placement and display scaling | PENDING | Current runtime test can verify only the attached host configuration; cross-monitor and alternate DPI remain pending. |
| Dialog latency | PENDING | Record first open and subsequent open durations separately. |
| Startup/shutdown/profile and column state regression | INCONCLUSIVE — fixture launch; source/test regression PASS | The app process exited before the main window appeared. No source-level regression is established. Event-log query was denied by the host, so no Windows crash record could be inspected. No retry was made. Existing personal profiles and open Edge were untouched. |

The comparison distinguishes documented API capabilities from acceptance on the actual host. A compiling builder and parser tests do not prove a usable Windows modal. D6 Technical GO and Product GO remain separate and outstanding. RSS remains disabled.

## F2.2A gate

**Status: implementation candidate; host runtime is unverified.** The executable built, but the agent-side disposable launch ended before a targetable window appeared. Do not treat the modal or toolbar menu as runtime-passed. The owner review build is ready; first obtain a responsive normal fixture window, then verify menus and the modal before considering the gate. Do not migrate Add Column, workspace management, profile management or Settings into modals until the owner accepts repeated Edit Column rendering and interaction.

## Review build and focused host check

Executable: `target/f2_2a_build/release/polydeck-plus.exe`.

Run from the repository root to create fresh disposable config, cache, diagnostics and profile roots (no `LOCALAPPDATA` override):

```powershell
cargo run --release --locked --offline --target-dir target/f2_2a_build --bin d6_1_runtime_launcher -- target/f2_2a_build/release/polydeck-plus.exe --columns=1
```

If a responsive fixture appears, verify the native workspace overflow menu opens without changing the website rectangle; select Rename Column from its native context menu and check the modal's visible title/URL, initial title focus, Save, Cancel, Escape, standard close, repeated reopen, and owner focus restoration. Save the unchanged URL to confirm the website does not reload, then cancel another edit and confirm that the title/URL and fixture view are unchanged. Record first and subsequent open latency. Close the fixture normally. If the window does not appear or the app is unresponsive, stop and report its launcher diagnostics folder; do not launch repeated builds.

No screenshot is included yet: capturing a screenshot of a modal/menu that never became visible would be misleading. A privacy-safe screenshot remains pending the first successful fixture presentation.
