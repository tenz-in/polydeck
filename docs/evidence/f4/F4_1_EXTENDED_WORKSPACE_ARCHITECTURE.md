# F4.1 — Extended Multi-Column Workspace: Architecture and Resource Budget

**Baseline:** `830408e`  
**Review status:** F4.1 investigation complete; F4.2 production implementation not authorized  
**Scope:** Windows desktop only; local synthetic fixtures; no authenticated or live websites

## Decision record

The owner authorized F4 on 2026-12-07. F3 Persistent Reading Position is **deferred**, not rejected or completed. Keep GitHub Issue #2 open, preserve every F3 report/prototype/result, and conduct no further F3 research under this authorization. Native WebView state retention and close-to-tray are also deferred. This package makes no production code, workspace-schema, dependency, capability, or profile changes.

**Recommendation: CONDITIONAL GO for a bounded F4.2 implementation spike, not for raising the production limit.** The local native-child geometry/clipping premise is supported by source and a running WebView2 fixture. The proposed top-level wheel route failed in the runtime fixture: WebView2 consumed ordinary wheel input before the owner-window subclass saw it. A stable supported path for consuming Alt+wheel over website content remains unproven. Keep the production maximum at four until the input path and an eight-view resource budget are validated. Do not release Alt+wheel behavior based on this experiment.

## Evidence classes

- **Documented capability:** Windows child windows are confined to the parent's client area; WebView2 controller bounds are relative to the supplied parent HWND; WebView2 creates a child window under that parent.
- **Pinned-source finding:** Tauri 2.13.0 exposes unstable child WebViews. Wry 0.58.2 creates a per-view wrapper HWND with `WS_CHILD | WS_CLIPCHILDREN`, initializes the WebView2 controller on that container, and exposes the controller/environment through `with_webview`. The Tauri compatibility module does not expose Wry's wrapper HWND directly.
- **Runtime evidence:** the isolated probe built against the pinned stack and displayed three synthetic local WebViews, including partial left/right views. The outer native client area visibly clipped both edges. A vertical wheel scroll over one fixture moved that view while the other two stayed in place. The native owner-window subclass recorded zero wheel messages.
- **Pending:** Alt+wheel consumption by WebView2 and supported per-view interception; production geometry synchronization; high-count resource/stability matrix; DPI/monitor transition behavior; horizontal touchpad route.

## Test environment

Runtime probe executed on Windows 11 x64 using the installed WebView2 Evergreen runtime. The exact runtime build and display-scaling mode were not captured. Tauri/Wry/WebView2 bindings used by the isolated crate were pinned to Tauri 2.13.0, Wry 0.58.2 (transitive), `webview2-com` 0.39.1 (transitive), and `windows-sys` 0.61.2. No production dependency changed. The prototype used a 1080×760 logical window and three 520×710 logical fixture bounds with deliberate partial left/right positioning. It did not collect performance samples.

## 1. Existing geometry and configuration

`src/main.rs` and `src/workspace.rs` each enforce `MAX_COLUMNS = 4`. Workspace JSON is version 3. Validation requires one to four columns; stable column IDs, URL, title, relative width, profile ID, type, selected column, active workspace and theme are already represented. `LayoutState::focused_id` is runtime state, not currently a persisted workspace field. Horizontal viewport position is not represented.

The current `apply_layout` derives each native WebView's bounds from application client size, scale factor, the fixed shell height, and relative column widths. All columns are positioned in one viewport; at widths below 900 logical pixels only the selected view is visible and receives the full content rectangle. Focus mode similarly shows one column at full width. It currently has no virtual workspace extent or horizontal offset.

`switch_workspace_views` creates the destination workspace views before closing old views. That preserves the current workspace until replacements exist, but can temporarily hold both workspace view sets. At an eight-view cap the transition could transiently create up to 16 website WebViews. This needs an explicit resource-bounded switch policy in F4.2.

## 2. Native clipping and geometry findings

Microsoft documents that a WebView2 controller is created with a parent HWND, adds a native child window, and sizes its bounds relative to that parent. Windows confines a child window to its parent client area, so negative X and right-edge overflow were clipped in the runtime fixture. The probe used three 520 logical-pixel WebViews at X positions -32, 488 and 1008 in a 1080 logical-pixel window; it did not resize, reposition or overlap the columns. The screenshot was inspected live but not committed as an image artifact.

Important limit: this outer-client clipping does **not** create arbitrary CSS viewport clipping. Each view's host bounds must be the exact translated column rectangle. The Wry wrapper class includes `WS_CLIPCHILDREN`, not `WS_CLIPSIBLINGS`; sibling WebViews can overlap if the host assigns overlapping rectangles. Geometry must therefore be disjoint by construction. A shared, rounded physical edge array should be used for all adjacent bounds to avoid independent DIP-to-pixel rounding causing one-pixel gaps or overlaps at non-100% DPI.

Recommended F4.2 mapping, subject to runtime verification:

1. Keep one Rust-owned ordered layout with stable IDs, width values and selected ID.
2. Derive a virtual horizontal extent from column widths and current logical content height. Subtract one clamped viewport offset from each virtual X edge.
3. Compute the translated rectangles once; clip visibility by intersecting them with the application client viewport, and mark fully outside views invisible. Let the parent client rectangle clip partial edge views. Never rely on CSS overflow to clip native HWNDs.
4. Use the same edge positions and offset for shell headers/dividers and native content. Reserve the existing fixed toolbar and a compact navigation-control hit area; child bounds start below the toolbar and stop before that control surface.
5. Coalesce drag/scroll geometry updates to the UI loop. Recompute all bounds together on window resize, scale-factor change, monitor transition, reorder, divider resize, focus toggle and narrow-mode transition.

At `<900` logical pixels, retain current selected-column narrow mode and disable virtual horizontal scrolling; selected/next/previous controls should switch the full-width native view. On widening, restore the prior horizontal viewport anchor. Focus mode temporarily sets offset to the focused column and restores the saved viewport offset when focus mode exits.

No application toolbar, native dialog or menu should overlap native content: all native bounds remain within the content rectangle, never extend into the shell/dialog areas. Dialog/menu presentation must remain independent of horizontal geometry.

## 3. Horizontal input-routing prototype

Prototype source: [`spikes/f4_1_input_probe`](../../../spikes/f4_1_input_probe/README.md). It is a separate package pinned to Tauri 2.13.0 (`unstable`), Wry 0.58.2 through Tauri, WebView2 COM bindings 0.39.1, and `windows-sys` 0.61.2. It has three local `wheel_fixture.html` WebViews, no remote navigation, no invoke commands/capabilities, no authentication, and requires an explicit `--user-data-root`.

Release executable built: `target/f4_1_input_probe/release/polydeck-f4-1-input-probe.exe`. The probe's cargo lockfile is separate; the production `Cargo.toml`/`Cargo.lock` were unchanged.

### Result matrix

| Test | Result | Evidence/limit |
|---|---|---|
| Isolated prototype build | **PASS** | `cargo check --offline` and release build completed. Separate target directory and standalone lockfile; production Cargo graph unchanged. |
| Fixture loads in three real WebView2 child views | **PASS** | Three identical bundled `https://tauri.localhost/wheel_fixture.html` documents appeared. |
| Partial left/right native child clipping | **PASS — focused runtime observation** | Both viewport edges clipped at the top-level native client edge; no observed spill outside the window. This was a static geometry observation, not an all-DPI/resize/reorder test. |
| Independent vertical scroll | **PASS — focused runtime observation** | Scrolling the left fixture moved only that column; the other two remained at their original item. |
| Owner-window `WM_MOUSEWHEEL` visibility | **FAIL — this route** | A top-level `SetWindowSubclass` received zero vertical/horizontal wheel callbacks while WebView2 visibly scrolled the targeted fixture. This confirms that parent-only subclassing is not a reliable interception path for input consumed by the page. It does not prove that every possible supported WebView2 host route is impossible. |
| Alt+wheel behavior over WebView2 | **PENDING** | Agent UI input did not hold Alt and mouse-wheel together. The prototype's owner-level path did not see a normal wheel message; therefore no Alt gesture is claimed. One host-side test is included below if F4.2 owner review authorizes it. |
| Physical horizontal wheel / precision touchpad | **PENDING** | The probe did not exercise hardware-specific input. Windows `WM_MOUSEHWHEEL` forwarding applies only if the focused child passes the message to default processing; WebView2 may consume it as page input. |
| WebView2 process-family cleanup | **PENDING** | The probe window and root process closed normally and the UI inventory no longer listed it. Host CIM process attribution was unavailable, so the complete WebView2 descendant family was not verified. The disposable `target/f4_1_disposable` profile is retained. |
| Resize, DPI, multi-monitor, focus, reorder, narrow mode | **PENDING** | Not exercised by this small input/clipping probe. |

`wheel-events.json` contains zero counts after the normal close. The wheel count remains zero because the WebView2 child consumed the input; the vertical page movement itself was visible. The app's direct process was absent from `Get-Process` after close. A CIM query for full process-family command lines was denied; no WebView2 process was terminated and no profile directory was removed.

Regression/quality checks: root `cargo test --locked --offline` passed 31 tests (30 application + 1 metrics); both root and probe formatting checks passed; `git diff --check` passed; the isolated probe's offline release build passed. The standalone probe contains no test cases; its evidence is the Windows runtime observation above.

### Input design consequence

Windows documentation says wheel messages are first delivered to a focus/target child, then `DefWindowProc` propagates them only when the child passes them onward. In this fixture, WebView2 handles page scrolling and does not give the message to the owner subclass. The stable Tauri/Wry APIs inspected expose a WebView2 controller/core, but do not expose the internal renderer HWND or a documented host event for suppressing just Alt+wheel. Walking private Chromium child HWNDs or installing a system-wide low-level mouse hook would be brittle or overbroad and is not recommended. Raw-input observation alone also cannot suppress the page scroll.

Therefore the core gesture remains a **F4.2 blocker**. Before production work, a narrowly scoped review must either demonstrate a supported controller-level interception route on WebView2 or obtain owner approval to change the interaction requirement. A compact scrollbar inside the existing shell/header surface, plus accessible previous/next-column commands, is the dependable fallback design; do not claim that fallback satisfies the current Alt+wheel requirement without owner approval.

## 4. Candidate configured counts and lifecycle

Configured count, visible count and instantiated count are separate concepts. Candidate counts 8, 12, 16 and 24 are test targets only. No production limit has been raised.

| Model | Advantages | Costs/risks | F4.1 assessment |
|---|---|---|---|
| A. Instantiate every configured column | Preserves live DOM, navigation history and page state while horizontal scrolling; simplest column mapping | Memory and background CPU grow with configured count; switching currently may transiently double the number of views | Suitable only behind a small hard configured cap after measurement. |
| B. Visible views plus small offscreen buffer | Bounds live view count; creates adjacent content before it is exposed | Closing offscreen views drops volatile DOM/scroll/history; persistent profile retains site storage but does not restore live page state. Inactive views hidden rather than destroyed do not eliminate their resource cost. | Resource-conscious candidate, but state-loss behavior needs explicit product acceptance and measurement. |
| C. Lazy creation with bounded active lifecycle | Fast initial workspace shell if only selected/visible views are created; view count is predictable with a real eviction policy | Navigation/load delay on first reveal; evicting a WebView loses volatile page state and back/forward history; F3 semantic position is not available as a substitute | Candidate for F4.2 only if eviction/recreation UX is accepted; no F3 dependency. |

**Recommendation:** keep every currently visible WebView live and begin F4.2 with an eight-column **evaluation ceiling**, measuring the all-live case first because it preserves existing column behavior. Do not accept eight in product until it passes. Also measure the bounded visible-plus-one-neighbor option and quantify its state-loss tradeoff. Keep the currently accepted production count at four until those results and a reliable scroll gesture path are reviewed. Do not evaluate 12/16/24 until eight is within the memory and lifecycle budget.

For workspace switch, F4.2 should cap transient construction at the approved active-view budget. A candidate is to close the old active workspace's native views before creating the destination, keeping saved workspace JSON and persistent profiles intact; if creation fails, recreate the previous view set from its saved state and show a concise error. This can reload pages and loses ephemeral navigation/scroll state, which is explicitly not covered by F3. No change is authorized here.

## 5. Performance and resource evidence

No 8/12/16/24-view benchmark was run. The prototype used three local fixture views only and had no resource sampling harness. Do not extrapolate its result.

Existing accepted four-view D6 evidence remains useful solely as a baseline: a controlled four-view fixture measured a 212,938,752-byte peak private working set after five-minute settling. The original ten-launch cold-start criterion is not met (seven valid launches had median 8,619 ms). Active CPU, workspace-switch resource behavior and full Edge comparisons remain pending. First website WebView creation measured 5,740 ms in the F1 trace; subsequent views measured 198–287 ms in that same four-view startup. Those values are not predictions for eight views.

F4.2 benchmark sequence:

1. Existing four-view regression baseline on the same Windows host/runtime, disposable profile and static fixture.
2. Eight configured/eight live views; verify actual configured, visible and instantiated counts separately. Repeat startup, five-minute idle private working set and CPU sampling, one-view navigation responsiveness, horizontal movement/resize, normal close and profile cleanup.
3. Eight configured with visible-plus-one-neighbor bounded lifecycle; repeat the same sequence and record create/destroy and reveal latency plus navigation/history loss.
4. Attempt 12 only if eight is below the proposed thresholds and closes cleanly; then 16, and 24 only if 16 remains within budget. Stop the matrix after first material resource/lifecycle failure.
5. Keep the old cold-start metric and all F1/F6 gates unchanged. Use attributable PID plus process creation time, application image path, parent-child/process-family information, and `PROCESS_MEMORY_COUNTERS_EX2.PrivateWorkingSetSize`; do not substitute private bytes or total working set.

**Provisional F4.2 thresholds for owner review, not current acceptance:** eight static fixture views peak idle private working set ≤1.2 GB after five-minute settle; mean attributed idle CPU ≤1.0% over the following five minutes; horizontal offset action-to-native-bounds update p95 ≤100 ms; create/destroy/normal shutdown leaves no owned active process family after 30 seconds. Keep the original ≤4,000 ms ten-cold-launch target as a separate still-unmet release gate. Live website runs must be separately labeled because website complexity and network behavior add resource costs.

## 6. Horizontal scrollbar, selection and viewport persistence

Reserve a compact horizontal track/hit target within the current shell/header chrome instead of overlaying or extending native website rectangles. Show it only when virtual extent exceeds viewport width. Proposed visible track: about 4 logical px, with a larger keyboard/pointer hit target; retain the blue design tokens. Selected/new columns should be brought into view by minimal offset adjustment, not by changing any column width. The 4-F4.2 geometry/input work should include keyboard-accessible previous/next-column actions.

Persist viewport state per workspace only after geometry behavior is stable. Prefer a stable anchor `{column_id, intra_column_fraction}` over raw DIP offset: restore near the same column after resize/reorder/DPI changes, clamp to the current scrollable extent, and fall back to the selected column if the anchor was deleted. This is a workspace-layout preference, not reading-position persistence. Keep it separate from F3 post/scroll anchors.

## 7. Versioned configuration compatibility

Do not edit the current JSON schema in F4.1. In F4.2, preserve all workspace and column IDs, URLs, titles, relative widths, profile assignments, selection, theme and toolbar settings. Introduce a versioned additive migration for the increased count and optional viewport anchor (and any explicitly chosen focus persistence). Read v3 without dropping data; write a migrated file only through the existing safe atomic path, retaining a recoverable backup until validation is complete. Validate finite widths, unique IDs, maximum count, valid selected/anchor IDs, and offset normalization before native views are created. Existing malformed-config preservation/default-workspace behavior must remain unchanged. Never put credentials, cookies or tokens in workspace JSON.

## 8. Security and compatibility boundaries

No security or site compatibility changes were made. The probe has an empty capability list, no remote origins, a bundled fixture only, no JS-to-host commands, no elevated profile access and an explicit disposable profile path. Existing shell-only privileges, native menu/modal ownership, external website navigation policy, persistent profile isolation and generic URL rendering remain untouched.

No CSS/JavaScript was injected into websites; no website data was read; no API, scraping, backend, RSS, ad blocking, Android, or F3 functionality was added. The probe's simple fixture script is bundled local content and only generates synthetic vertical test items.

## References

- Microsoft, [Window Features — child-window clipping, bounds and input](https://learn.microsoft.com/en-us/windows/win32/winmsg/window-features).
- Microsoft, [ICoreWebView2Environment::CreateCoreWebView2Controller](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2environment?view=webview2-1.0.3856.49#corewebview2environment), including parent HWND and child-window behavior.
- Microsoft, [CoreWebView2Controller.Bounds](https://learn.microsoft.com/en-us/dotnet/api/microsoft.web.webview2.core.corewebview2controller.bounds?view=webview2-dotnet-1.0.3856.49), including parent-relative bounds.
- Microsoft, [Mouse Input Overview](https://learn.microsoft.com/en-us/windows/win32/inputdev/about-mouse-input), including wheel propagation when default processing forwards the message.
- Microsoft, [WebView2 performance best practices](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/performance), including the warning that resource use grows with WebView instances and recommendations to share environments and avoid unnecessary instances.

## 9. F4.2 proposal and acceptance criteria

F4.2 may start only after owner review of this report. Scope should be a bounded implementation package that:

- First proves a supported Alt+wheel interception path over the actual WebView2 content surface without changing ordinary vertical wheel behavior or intercepting unrelated input. If not possible, pause and request explicit owner scope change; a scrollbar/commands alone are not a pass for Alt+wheel.
- Adds horizontal offset to the single Rust-authoritative layout model and keeps native views, shell headers, dividers and hit targets aligned through scroll, resize, reorder, split resize, focus and narrow-mode transitions.
- Uses the viewport's true native client clipping for partial edges; proves no content overlaps the fixed toolbar, navigation track, native menus/dialogs or neighboring views.
- Migrates workspace schema without loss and preserves stable IDs, profile assignments, widths and selection. Adds an optional per-workspace viewport anchor only if the owner accepts it.
- Tests 4 and 8 first; sets the product cap only after runtime geometry, input, privacy, memory, CPU, startup, create/destroy, workspace switching, normal shutdown and process-family cleanup all pass. 12/16/24 remain later expansion gates.
- Retains all F1/F6 criteria, including the missed original startup target, and maintains independent Full Technical GO and Product GO decisions.

## 10. Focused host-side input reproduction

The probe built and ran on the current Windows host with its disposable root. To reproduce the missing input path after owner review, run the two commands in the [probe README](../../../spikes/f4_1_input_probe/README.md), then place the pointer over a fixture column and use a physical mouse wheel normally and with Alt held. Expected current result: normal wheel scrolls only the pointed WebView; the window caption's owner-level wheel counters remain unchanged and `wheel-events.json` reports zeros. This shows parent-only interception failure; it does not test a future per-view hook. Close the window normally. Keep the disposable profile until the WebView2 family is verified closed.

## Exit recommendation

**CONDITIONAL GO** for owner review of a limited F4.2 architecture/prototype package only. Do not expand the production column count yet. Required preconditions are (1) a supported, contained route for Alt+wheel over WebView2 content, or an explicit owner change to that criterion, and (2) an eight-view benchmark that validates a clear memory/lifecycle budget. Current production acceptance remains four columns; 12/16/24 are not approved capacities. Full Technical GO and Product GO remain outstanding.
