# F4.2C — Horizontal Workspace Stabilization

**Baseline reviewed:** `93ea292` (F4.2B)  
**Scope:** evaluation-mode isolation, Add Column capacity handling, and horizontal viewport input.  
**Status:** implementation and automated regressions pass; native interactive acceptance remains pending.

## Findings

### Evaluation-mode isolation

The F4.2B launch procedure passed `--phase-d-test-profile-root`, but `profile_root()` still recognized only the older `--phase-c-test-profile-root`. Evaluation mode required only the config and profile flags and silently fell through to the ordinary `LOCALAPPDATA` WebView2 profile root. This was a confirmed isolation defect: the configured route remained the bundled local fixture, but the process could have opened that fixture using the normal profile store. The screenshot's live Bluesky/Reddit columns cannot be attributed to this defect because the F4.2B evaluation route itself constructs only bundled fixture URLs.

The evaluation path now requires all four explicit roots (config, profiles, RSS cache, diagnostics), rejects non-absolute, overlapping, or non-empty roots, and uses the Phase D profile-root argument. It bypasses workspace loading and persistence, forces the local fixture route, suppresses the external-profile probe, and rejects that probe flag. All eight columns use only the disposable `generic` profile. The window title and each fixture page identify the synthetic evaluation and its `1/8` through `8/8` ordinal. A local ignored `evaluation-run.json` records the exact executable, process ID, effective roots, mode, lock acquisition and fixture assignments; only the sanitized manifest is committed.

At initial inspection, the desktop API returned one pre-existing `Polydeck+` window from `target/release/polydeck-plus.exe`; it was not opened or inspected. An Edge window was also present. This supports the possibility that a separate normal-mode window was visible during an evaluation attempt, but does not establish which process produced the owner's screenshot. No credentials, cookies, tokens, profile contents, or live website content were inspected. No user config/profile was changed.

The two controlled executions of the corrected release recorded eight local fixture views and successful config/profile locks. Their startup traces reached `all-website-content-ready` at 2,438 ms and 6,979 ms respectively; these are two environment observations, not a performance comparison. The UI bridge did not expose the new evaluation window. Shutdown/descendant cleanup therefore remains unverified, and the disposable roots were retained under ignored `target/` for safe later inspection.

### Add Column and capacity

The Rust `open_app_dialog` command remains registered and uses the accepted owned-dialog implementation and narrowly scoped capabilities. The F4.2B shell had a duplicated literal `4` in its Add/Restore button state, while Rust and workspace validation separately enforced the production maximum. The native workspace menu also left its Add item enabled and routed selection through `.click()` on the shell button; at capacity that button was disabled, so the selection could not provide useful feedback. These paths are now aligned to `columnLimit` from Rust's `LayoutSnapshot`: four in ordinary product mode, eight only for fixed synthetic evaluation geometry. In product mode, Add Column opens the existing dialog below the limit and announces the capacity at the limit. The native menu item is disabled with an explicit capacity label when full. Evaluation mode cannot add non-fixture content.

The owner's exact message (“The workspace menu could not open. Try again.”) is emitted only when the `open_workspace_menu` invocation fails. That native popup command, its registration, and its owner window are unchanged from the accepted F2.3 UI path. The agent desktop could not target the new window to reproduce the menu call or retrieve the underlying native error; the trigger for that specific popup failure remains **INCONCLUSIVE**, not fixed or passed. Dialog rendering and menu interaction also remain pending host validation.

### Horizontal navigation

The previous range handler queued every `input` event on a serialized promise chain. Each returned snapshot then rewrote the range value from Rust, even while the user was still dragging. A burst of pointer positions could therefore build a stale queue and pull the thumb back during interaction. The shell now retains the pointer/keyboard value while interaction is active and coalesces pending requests to the latest offset; it persists the final value when the interaction ends. Rust still validates and clamps the offset, derives the stable column anchor, and applies the same rounded geometry to native WebViews. The update path changes bounds and visibility without creating, navigating, or selecting a WebView. The eight-view geometry tests now verify first, middle and final viewport positions, including the final column edge, stable native view labels and unchanged selected ID.

The viewport command does not update selection. Headers are synchronized from the same Rust geometry snapshot as the WebView rectangles. Physical drag, Previous/Next behavior, visible clipping, menu/dialog coexistence and no-reload behavior could not be observed because the window was not targetable; these are **PENDING**.

## Validation record

| Check | Result | Evidence / limitation |
|---|---|---|
| F4 evaluation root isolation and manifest | **PASS — source + controlled launch** | Correct executable `target/f4_2c_build/release/polydeck-plus.exe`; eight bundled synthetic routes; four explicit non-overlapping disposable roots; config/profile locks acquired. Sanitized record: [manifest](F4_2C_SANITIZED_EVALUATION_MANIFEST.json). Exact local paths remain in ignored target diagnostics only. |
| Evaluation startup to local content ready | **PASS — startup telemetry only** | Both controlled runs recorded all eight views ready; [sanitized stages](F4_2C_EVALUATION_STARTUP.csv). Not visual runtime acceptance or a benchmark. |
| Existing window attribution for owner screenshot | **INCONCLUSIVE** | A pre-existing normal-build window was present, but its contents were not inspected; no process/window link to the supplied screenshot exists. |
| Runtime native menu failure root cause | **PENDING / INCONCLUSIVE** | Command registration, capability path and owned-window source match the accepted baseline. No targetable evaluation window; underlying native error was not captured. |
| Add Column capacity source behavior | **PASS — automated/source** | Rust snapshot carries the mode-specific limit; normal product stays at four; evaluation is fixed and cannot add remote pages. Native modal interaction remains pending. |
| Horizontal first/middle/last geometry and selection independence | **PASS — automated** | Rust test covers eight views, clamps to final offset, preserves view labels and selected ID. |
| Physical scrollbar drag and responsive thumb | **PENDING** | No input was performed against the actual native window. |
| Headers/content clipping, no overlap or snapback | **PENDING** | Geometry model and coalescing source are covered, but no visual runtime observation. |
| No WebView recreation/navigation during horizontal movement | **PASS — source review; runtime pending** | Command only updates bounds/visibility; no create/navigate path is invoked. Page-state retention needs host confirmation. |
| Add Column native dialog below four columns | **PENDING** | Correct command route retained; no visible runtime interaction. |
| Duplicate/additional product capacity feedback | **PASS — source + unit** | UI notice and disabled native menu item report the four-column limit; runtime menu display pending. |
| App process shutdown and WebView2 family cleanup | **PENDING** | No targetable window or complete process-family observation; no claim of normal cleanup. Disposable roots retained. |
| Regression suite | **PASS — automated** | `cargo test --offline`: 39 app tests plus 1 metrics test; `node --check` for both changed scripts; 8 Node UI/source regression tests. |
| Release build | **PASS — compile** | `target/f4_2c_review_build/release/polydeck-plus.exe`; compile is not native visual acceptance. |
| Privacy-safe screenshot | **PENDING** | No screenshot was captured from the synthetic window because the desktop UI bridge could not target it. |

## Owner reproduction

Use an ordinary Windows PowerShell window from the repository root. Run each command in a separate window and close the test window normally with **Alt+F4** before another run. No command changes `LOCALAPPDATA`.

### A. Normal product-mode regression

This intentionally loads the existing product configuration and profiles. Run only when you want to test the normal workspace:

```powershell
$exe = (Resolve-Path 'target\f4_2c_review_build\release\polydeck-plus.exe').Path
& $exe
```

Below four columns, use **Add Column** and confirm the existing owned dialog opens. With four columns, use Add and verify the message names the `4-column limit`. Open the workspace selector to verify the native menu. No live account action is needed.

### B. Isolated eight-column evaluation

This creates a new unique root name and leaves its data under ignored `target/`. Do not replace any argument with a normal app-data/profile path:

```powershell
$root = Join-Path (Get-Location) ('target\f4_2c_eval_' + [guid]::NewGuid().ToString('N'))
$exe = (Resolve-Path 'target\f4_2c_review_build\release\polydeck-plus.exe').Path
& $exe --phase-f4-eval-eight-columns `
  --phase-c-native-views 8 `
  --phase-d-test-config-root (Join-Path $root 'config') `
  --phase-d-test-profile-root (Join-Path $root 'profiles') `
  --phase-d-test-rss-cache-root (Join-Path $root 'rss-cache') `
  --phase-d-test-diagnostics-root (Join-Path $root 'diagnostics') `
  --phase-d1-window-width 1200
```

Expected: the title says **F4.2C Synthetic Evaluation**; every page and header is numbered `Synthetic fixture n/8`; all content is the bundled local fixture. The manifest under the generated diagnostics directory must say eight views, four disposable roots, generic-only profiles and `bundled-synthetic-site-probe`. Drag the horizontal thumb from the far left to the far right, then use Next repeatedly. Confirm fixtures 1 through 8 can be revealed, headings/content move together, selection does not change, and no fixture reloads. Close normally. Do not remove the profile root until WebView2 cleanup has been verified.

The older `d6_1_runtime_launcher` is not used for this evaluation: it supports one to four fixture columns and writes a saved normal-mode workspace. A direct executable launch is needed for the fixed eight-view mode.

## Decision

The confirmed evaluation-profile-root defect and queued-input thumb race are corrected with bounded changes. The exact native menu invocation error and all visible interaction checks remain pending because the agent could not target the application window. F4.2C is therefore ready for **owner review with targeted runtime checks pending**, not acceptance. F3 remains deferred; F5, F6 (Feed Rewind), and F7 remain in the roadmap and have not started.
