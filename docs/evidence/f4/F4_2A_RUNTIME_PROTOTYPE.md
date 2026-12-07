# F4.2A — Extended Workspace Runtime Prototype

**Status:** isolated runtime prototype complete; owner review gate pending  
**Baseline:** `8c2de2a`  
**Production status:** unchanged; four-column limit remains

## Decision summary

The isolated Tauri/WebView2 prototype demonstrates Rust-owned horizontal geometry for four and eight live synthetic fixture views. Headers and child WebViews move together, off-viewport views remain instantiated, selection can reveal a column, and an independent scroll action can move the viewport without changing selection. The prototype does **not** demonstrate a supported Alt+mouse-wheel route, a production-ready resource budget, or the acceptance of an eight-column product limit.

Recommendation: **CONDITIONAL GO for review of a narrowly scoped F4.2B production proposal only.** Keep the production maximum at four until the physical gesture route, settled resource/lifecycle behavior, full geometry matrix, persistence and release-gate impacts receive separate acceptance.

## Feasibility: Alt+wheel input

The previously attempted top-level window subclass did not receive wheel input over WebView2 content; the website retained ordinary vertical scrolling. That route was not repeated.

Microsoft documents `ICoreWebView2ControllerOptions4::AllowHostInputProcessing`, introduced with WebView2 SDK/runtime 1.0.3351.48 (Runtime 138). It permits host-process input handling before WebView processing for windowed controllers; it does not affect composition hosting. The pinned Tauri/Wry integration creates native child WebViews but does not expose this per-controller option or a supported per-view input interception callback. Adding a global mouse hook, traversing private Chromium HWNDs, or injecting page handlers would violate the approved constraints. The documented option therefore does not currently provide a supported seam in this pinned stack.

Sources: [WebView2 controller options 4](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2controlleroptions4?view=webview2-1.0.3967.48), [WebView2 SDK release notes 1.0.3351.48](https://learn.microsoft.com/en-us/microsoft-edge/webview2/release-notes/sdk/1-0-3351-48), [Wry issue #1836](https://github.com/tauri-apps/wry/issues/1836).

**Decision:** Alt+wheel remains **PENDING**. The visible horizontal scrollbar and Previous/Next controls are a prototype navigation fallback, not an acceptance substitute for the required gesture. A physical Alt+wheel check is still needed on a normal Windows host if a supported Tauri/Wry seam is identified.

## Isolated prototype

The code lives under `spikes/f4_1_input_probe/`; production Rust, workspace schema, browser profiles, capabilities and dependency graph are unchanged. The harness requires an explicit `--user-data-root` and accepts only `--views 4` or `--views 8`. It uses bundled local synthetic HTML, CSS and JavaScript. The shell exposes no Tauri command or privileged capability to content WebViews. Its local control route is parsed in Rust, accepts only validated numeric state plus an explicit `action=select|scroll`, and is intercepted before navigation.

Rust owns the horizontal extent, offset, selected index, column widths, native bounds and the common rounded physical edges. WebViews are positioned as native child views; the fixed shell toolbar and horizontal scrollbar occupy separate bounds. Pointer/resize events recalculate native geometry. The visible scrollbar updates the viewport without destroying the off-screen views. The `select` action reveals a selected column; the `scroll` action changes only the viewport offset. This explicit distinction fixed an observed prototype regression where a scroll action re-revealed the currently selected view and snapped the offset back.

Spike direct pins: Tauri `=2.13.0` with `unstable` for child WebViews, `tauri-build =2.8.0`, and `windows-sys =0.61.2` with Win32 window/input and process/memory APIs. Process attribution uses the recursive Toolhelp PID family plus process creation FILETIME; memory is `PROCESS_MEMORY_COUNTERS_EX2::PrivateWorkingSetSize`. No new production dependency was introduced. The spike’s added Toolhelp/process-status feature selection is isolated to its manifest.

## Runtime evidence

Agent-side Windows host: Windows 11 Home 25H2; Intel i5-10500H, 16 GiB RAM; 1920×1200 displays at 150% scaling. All runtime content was synthetic and local. Four- and eight-view runs used fresh, explicit disposable WebView2 profile roots. The recorded window dimensions were approximately 1280×820 logical pixels. A 100% scaling run was not performed.

| Check | 4 views | 8 views | Status and limits |
|---|---:|---:|---|
| Configured native content views | 4 | 8 | **PASS — prototype**; shell is a separate 1 WebView |
| Initial fixture page-load completion, earliest/latest | 0.90–1.51 s | 1.05–2.95 s | **Observed, exploratory**; not a cold-start benchmark and page-load callbacks later recurred after shell route activity |
| Initial shell page-load completion | 1.81 s | 2.75 s (one run), 3.18 s (fixed-route run) | **Observed, exploratory**; not the approved application native-view-ready startup metric |
| Family private working set, first ~22 s | 166.1–188.5 MB over 5 samples | 247.6–284.5 MB over 4 samples; fixed-route run 247.8–275.8 MB over 4 samples | **Exploratory only**; different run durations and interactions; not five-minute settled idle, and not comparable Edge workloads |
| CPU | 1.82–2.58% after initial sample (four early intervals) | Exploratory 8-view run: 3.31–4.42%; fixed-route run: 0.21–0.86% (three early intervals each) | **PENDING for idle/active acceptance**; values are harness family summaries during startup and manual interaction, not a settled idle interval or standardized active workload. |
| Horizontal geometry update calls | One update 0.57 ms | Selection/offset updates about 10–17 ms in the exploratory run; fixed-route range calls 0.54–17.4 ms | **Observed, exploratory**; instrumentation measures the host `set_bounds` sequence, not end-to-end visual latency |
| Window close / direct process-family cleanup | Window closed; no active attributed `(PID, creation time)` matches at immediate post-close check | Same | **PASS — immediate observation only**; not a natural-exit latency distribution or extended cleanup test |

The measurements do not establish a settled idle resource budget or an accepted 4-versus-8 performance comparison. CPU values are serialized by the existing harness in a `FAMILY_CPU` row, stored under a field named `kernel_100ns`; the report decodes that row as percent but does not treat it as independently auditable CPU-counter evidence. During the post-fix eight-view interaction, the shell showed the viewport moving to reveal columns 2–4 while retaining eight configured views and the selected-column state. UI inspection also confirmed aligned header/content positions and partially visible edge columns. The accessibility setter does not reliably represent physical pointer dragging; final physical scrollbar-drag coverage remains **PENDING**. The earlier pointer interaction exposed the route/selection coupling described above; the code and parser regression test now distinguish these actions, but physical drag verification was inconclusive in the final run.

The debug harness ran interactively with an explicit disposable root. A release build compiled, but direct release invocation exited without a window, summary or process-family CSV. That is **INCONCLUSIVE** and the release executable is not presented as a validated runnable artifact. A fresh `Start-Process` launch of the debug binary with a new explicit root also did not expose a window or produce telemetry. No additional retry was made without a new diagnosis. This launcher-specific issue does not invalidate the earlier interactive debug sessions, but prevents claiming repeatable direct-launch validation.

The synthetic content’s per-view counter was not successfully changed through the final accessibility interaction, so independent mutable fixture-state retention across navigation is **PENDING**. Earlier F4.2 exploratory evidence reported retained scroll/item state for a view; this report does not upgrade that to a complete pass. No page reload was visible during horizontal navigation, but the recurring shell `PageLoadFinished` callbacks mean reload-free navigation should be confirmed with an explicit document-generation marker in the next spike.

## Sanitized resource samples

The raw CSVs remain in ignored `target/f4_2a` and include local PID/creation-time attribution needed for test cleanup. The committed sample copy omits identifiers and paths. Values below sum attributed family private working set at aligned early sample times; they are not idle acceptance results.

| Run class | elapsed seconds | family private working set bytes | view count |
|---|---:|---:|---:|
| 4-view | 1.6 | 166,064,128 | 4 |
| 4-view | 6.6 | 188,461,056 | 4 |
| 4-view | 11.6 | 184,160,256 | 4 |
| 4-view | 16.6 | 183,918,592 | 4 |
| 4-view | 21.6 | 184,209,408 | 4 |
| 8-view (exploratory) | 2.6 | 247,558,144 | 8 |
| 8-view (exploratory) | 7.6 | 284,524,544 | 8 |
| 8-view (exploratory) | 12.7 | 280,092,672 | 8 |
| 8-view (exploratory) | 17.7 | 279,937,024 | 8 |
| 8-view (fixed-route regression run) | 3.1 | 247,758,848 | 8 |
| 8-view (fixed-route regression run) | 8.1 | 265,879,552 | 8 |
| 8-view (fixed-route regression run) | 13.1 | 261,447,680 | 8 |
| 8-view (fixed-route regression run) | 18.1 | 275,849,216 | 8 |

These are early observed values, not a settled idle/peak envelope or a validated comparative benchmark. The repeated shell callbacks and lack of CPU deltas are measurement limitations.

## Tests and security

- `cargo test --offline --manifest-path spikes/f4_1_input_probe/Cargo.toml --target-dir target/f4_2a`: **PASS, 3 tests**, including strict action parsing and rejection of missing/ambiguous route parameters.
- `cargo build --offline --release --manifest-path spikes/f4_1_input_probe/Cargo.toml --target-dir target/f4_2a`: **PASS — compilation** only; direct runtime behavior is inconclusive as described above.
- No production source, capabilities, configuration, authenticated profile, workspace data or production dependencies were modified.
- No remote website was opened, no site identity was spoofed, and no page script/style was injected.
- Disposable windows were closed normally. Immediate process-family cleanup checks matched no active processes by PID plus creation time. Disposable profiles are retained under ignored `target/f4_2a` pending a later explicitly bounded cleanup; authenticated profiles are untouched.
- Privacy-safe runtime screenshots could not be exported from the computer-use bridge into repository files during this run; screenshot artifact is **PENDING**. The local synthetic screenshots were visually inspected during the runtime session.

## F4.2B proposal for review

If approved, keep the first implementation spike bounded to the horizontal viewport layer: a Rust-owned extent/offset and common rounded-edge geometry, persistence through a stable column anchor, native scrollbar and keyboard/previous-next fallback. Preserve existing WebView instances and selected/narrow/focus behavior. Do not increase the production maximum until the eight-view lifecycle, settled memory/CPU, resize/DPI, restart persistence and all four/eight comparison checks pass.

Before productionizing Alt+wheel, identify a supported and stable Tauri/Wry input seam, or seek an explicit product decision to accept another discoverable horizontal-navigation control. Do not silently substitute the scrollbar for the required gesture. Do not migrate frameworks or use private WebView2 input internals.

## Host-side Alt+wheel check (only if a supported input seam is later available)

Use the debug executable at `target/f4_2a/debug/polydeck-f4-1-input-probe.exe` with a new empty disposable root and `--views 8`. Hover a fixture WebView and turn the wheel normally: only that fixture’s vertical position should change. Then hold Alt and turn the wheel: only the workspace offset should change, the selected view should remain selected, and no fixture vertical position should move. Repeat at both ends of the horizontal range, with the window resized, and after normal close. Do not use an authenticated profile.
