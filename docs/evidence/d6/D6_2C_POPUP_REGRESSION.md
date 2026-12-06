# D6.2C — Blank Native Popup Regression

**Starting commit:** `766cddd60e7a774bacb54913ff26f593058d87ae`
**Status:** Source correction and automated regression checks complete; owner-host popup interaction remains pending.

## Root-cause finding

The owner observed a native window above website surfaces, but with no menu content. Source inspection confirmed a popup lifecycle race:

1. `WindowBuilder` created a visible, focused native window.
2. The child WebView was added afterward and had to load the bundled local document.
3. Menu content and theme were set later by a deferred JavaScript file.
4. No page-load/readiness check delayed showing the native window, and there was no visible fallback if asset loading or JavaScript initialization failed.
5. If child WebView creation returned an error, the already-created native window was not consistently closed.

That ordering allows a white native surface to appear before its HTML, CSS and JavaScript are ready. When initialization does not complete, the code had no error state or timeout to remove the empty window. This is the source-confirmed cause of the blank-window behavior. The exact low-level trigger on the owner's machine (asset resolution, WebView startup, CSP or a JavaScript exception) was not captured; it is not claimed as individually diagnosed.

The bundled resource configuration is `frontendDist: "web"`; `shell-popup.html`, its stylesheet and script are in that directory and referenced with same-origin relative paths. The configured CSP allows same-origin scripts and styles and does not permit inline scripts. `node --check` passes for the popup and settings scripts. Native initialization data is installed only for the exact `https://tauri.localhost/shell-popup.html` document. No external resource or remote origin was added to the CSP.

## Correction

- Owned menu and settings windows are created hidden and unfocused.
- Child-WebView creation errors close the partial native window before returning an error.
- On the exact local document's `PageLoadEvent::Finished`, Rust checks the corresponding JS-ready flag through the pinned Tauri WebView evaluation callback. The window is shown and focused only after the menu/settings DOM has rendered and theme initialization has completed.
- A failed JS initialization retains a static local error state with a close route. The native callback also exposes that state and announces the error to the shell.
- A five-second watchdog closes a popup whose document never reaches a settled load state and reports the failure through the shell status region. It is a one-shot bounded thread and exits after success, dismissal or timeout.
- The shell-only capability remains assigned only to the `shell` WebView. Popup views keep distinct labels, denied permission/new-window handling, and strict local-document/action navigation. The fallback close link reaches only the allowlisted local dismissal route.
- Settings follows the same hidden-until-ready lifecycle and has its own static fallback; its theme choice is applied before its ready flag.
- List popup height is derived from its item count. Column overflow height includes its optional width hint. Popup width and height are clamped to the monitor's logical work area. Existing compact widths and blue tokens are retained.

## Popup coverage

| Popup | Document/data | Automated/source result | Native runtime result |
|---|---|---|---|
| Column overflow | `shell-popup.html`; selected column, actions and profile choices | **PASS (source)**; exact-route/action and dimensions tests | **PENDING** |
| Workspace selector | Same bundled document; workspace choices | **PASS (source)**; content-derived height | **PENDING** |
| Column/profile selector | Same bundled document; column choices and profile control | **PASS (source)**; profile action allowlist retained | **PENDING** |
| Add Column | Same bundled document; preset and title/URL form | **PASS (source)**; initialization guarded | **PENDING** |
| Workspace manager | Same bundled document; create/rename/duplicate/delete panel | **PASS (source)**; initialization guarded | **PENDING** |
| Settings | `settings-popup.html`; theme and toolbar controls | **PASS (source)**; settings route tests retained | **PENDING** |

Runtime content rendering, form submission/action behavior, focus, dismissal, monitor placement and Windows scaling are not passed by compilation or unit tests.

## Validation and environment

- `cargo fmt --all -- --check`: **PASS**.
- `cargo test --locked --offline`: **PASS**, 21 tests, 0 failures.
- `node --check web/app.js`, `web/shell-popup.js`, `web/settings-popup.js`: **PASS**.
- Release asset probe found `shell-popup.html`, `settings-popup.html`, and the static fallback strings inside the built executable: **PASS (packaging evidence)**. This confirms the frontend files are embedded; it does not by itself prove a native WebView loaded them.
- `cargo build --release --target-dir target/d6_2c_build --locked --offline`: **PASS**. Current executable: `D:\Projekte\Polydeck+\target\d6_2c_build\release\polydeck-plus.exe` (14,107,648 bytes; 2026-12-06 19:41:38 UTC).
- `git diff --check`: **PASS**.
- The disposable runtime launcher selected separate configuration, profile, cache and diagnostics roots and did not override `LOCALAPPDATA`. The new isolated executable process exited before exposing a targetable window; its captured output log was empty. No Windows Security prompt was interacted with, and the existing owner Polydeck+ window/profile was left untouched. Therefore native popup interaction is **PENDING**.
- An in-place release rebuild could not replace `target/release/polydeck-plus.exe` because the owner's running Polydeck+ process held that file open. That process was left running; the updated release was built to the alternate path above.

No owner authentication, cookies, session tokens, personal workspace settings or personal-feed screenshots were used.

## Acceptance state

The lifecycle race and unhandled creation/load failure paths are corrected in source. The native popup is no longer shown before its local content has initialized; failure paths report an error instead of leaving a blank visible window. All exact host visual/interaction acceptance checks remain **PENDING** until the new build is opened through the disposable launcher on a host where it remains targetable. Product GO and full Technical GO are not claimed. Do not proceed to D6.3 until the owner confirms the menus work.

## Normal-host check

From the repository root, launch the new executable through the disposable-root launcher (do not launch it directly):

```powershell
cargo run --release --target-dir target/d6_2c_build --bin d6_1_runtime_launcher -- target/d6_2c_build/release/polydeck-plus.exe
```

Use only its fixture columns and disposable profiles. Verify that each column overflow, workspace selector, narrow column/profile selector, workspace manager, Add Column and settings popup shows content (or a visible error state) without a blank window. Test the Rename/Change URL and Close Column actions; profile selection; workspace choice and disposable create/rename/duplicate/delete; Add Column form; settings theme and toolbar actions. Check first focus, Tab, Escape, outside click, focus return, and placement at window/monitor edges. Confirm the theme is correct before content appears. Do not sign in or use the normal application profile. Report any error text without including personal data.
