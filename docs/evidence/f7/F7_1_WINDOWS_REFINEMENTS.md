# F7.1 — Windows Refinements and Modifier-Wheel Review

**Baseline:** `08464d7`
**Status:** Ready for owner review; owner review pending. No Full Technical GO or Product GO is claimed.

## Decision summary

- Keep the ordinary product limit at four columns. The extended review mode remains isolated and does not change production capacity.
- Defer Alt+wheel horizontal navigation as a desirable enhancement. The supported route is not exposed by the pinned Tauri/Wry stack without a framework patch or a prohibited input/injection technique. Keep the existing horizontal scrollbar and Previous/Next navigation.
- Source review found no concrete horizontal geometry defect requiring a production change. The accepted first-to-last viewport movement remains Rust-authoritative and does not change selection or recreate WebViews.
- No visual redesign or new product feature was justified by this bounded review. Existing menus, dialogs, themes, column controls, Feed Rewind and filtering behavior are preserved.
- A fresh four-view idle sample passed the existing four-view private-working-set threshold. Its close phase did not produce the required lifecycle trace, so shutdown remains inconclusive. Eight-view measurement is reported separately below; it does not establish an eight-view release threshold.

## Modifier-wheel feasibility

F4 evidence already showed that a parent-window-only wheel subclass receives no wheel events while WebView2 owns the pointer; the page continues its normal vertical scroll. That path cannot safely translate wheel input into horizontal workspace movement.

The documented WebView2 `ICoreWebView2ControllerOptions4::AllowHostInputProcessing` option allows a host to receive input before the WebView processes it. It must be set on controller options before controller creation and applies to windowed controllers. In the pinned application, Wry creates and consumes those controller options internally; Tauri exposes the controller only after creation. The pinned Wry public per-WebView API has no pre-creation setting for this option. Enabling it would therefore require changing/vendoring the framework boundary and would affect native input behavior across the application. No such change was made.

Microsoft documents the option in [ICoreWebView2ControllerOptions4](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2controlleroptions4?view=webview2-1.0.3967.48). The upstream [Wry request to expose host input processing](https://github.com/tauri-apps/wry/issues/1836) remains the relevant integration path. This package does not rely on global hooks, private Chromium window traversal, framework forks, or website scripts. Ctrl+wheel is left to the browser’s normal zoom behavior.

**Result: DEFER.** Revisit only if a supported per-WebView host-input option becomes available and can be tested without breaking ordinary wheel scrolling, pointer capture, resize interaction, or accessibility. The current scrollbar and Previous/Next controls remain the supported horizontal navigation.

## Horizontal workspace and UI review

Reviewed the current shell event path, command registration/capability entry, Rust clamping and geometry application, shell snapshot, narrow/focus handling, and F4.2E owner/runtime evidence. The offset is independent of selected column, and horizontal movement retains existing WebView instances. No new mismatch or snapping defect was found in this review. Existing F4.3 owner functional acceptance is retained; unverified technical items remain open in the F4 ledger.

The ordinary layout still supports at most four columns. The eight-column F4 review path requires explicit review mode and four fresh disposable roots. No owner review was performed for F7.1, and no owner acceptance is inferred from agent runtime evidence.

## Disposable capacity measurements

The existing `phase_c_metrics` utility ran release builds with its process-family attribution (verified root image, PID/creation-time records, recursive Toolhelp32 parent tree) and the correct `PROCESS_MEMORY_COUNTERS_EX2.PrivateWorkingSetSize` metric. Runs used synthetic local fixture content and disposable config/profile/cache/diagnostics roots. `LOCALAPPDATA` was not overridden. Personal website profiles and the Edge window were not used. Raw CSVs with transient process identifiers remain under ignored `target/f7_1_review/evidence`; the committed summary contains no PIDs, paths, or machine-specific identifiers.

| View count | Launch to native-view ready | Idle interval | Private working set after settle | Private bytes | Total working set | Process family | Shutdown | Assessment |
|---:|---:|---:|---:|---:|---:|---:|---|---|
| 4 | 1,901 ms (single run only) | 300 s settle + 300 s sampled; 61 measured samples | Peak 264,716,288 B; mean 263,369,308 B | Peak 391,458,816 B | Peak 1,020,190,720 B | 16 attributed processes | Inconclusive; close trace missing | **PASS** for existing ≤1.2 GB idle threshold on this run. The one startup value is not a cold-start median. |
| 8 | 2,275.9 ms (single run only) | 300 s settle + 300 s sampled; 61 measured samples | Peak 467,415,040 B; mean 463,244,305 B | Peak 633,008,128 B | Peak 1,430,470,656 B | 20 attributed processes | **PASS** on this run; process family absent 1,716 ms after close, disposable roots cleaned | Exploratory only. No eight-view threshold is defined. |

The repeated four-view run reached the end of its measurement interval and wrote a valid summary. The harness entered its 30-second normal-close window, but a verified close action was not delivered before the deadline. At timeout, the process family was still attributed as active; a later read-only process query found the recorded PIDs absent. No process was forcibly terminated. Because no close/exit lifecycle trace or exact natural-exit time was captured, this is **INCONCLUSIVE** shutdown evidence, not a pass or a proven application defect. The earlier accepted four-view idle result of 212,938,752 B remains valid and unchanged in the release criteria.

The first eight-view attempt was rejected by the app's existing disposable-root validator because the metrics utility used a directory name without the required `run-` prefix. The utility was corrected to use a unique `run-*` directory for review mode, and an automated test now checks that eight-view roots are empty and removable. That failed setup attempt produced no capacity result. A clean retry completed the full interval and normal close, then removed its disposable roots.

The eight-view measurement is exploratory only: the approved release criteria specify a four-view threshold, not an eight-view limit. Do not raise the ordinary product capacity based on a memory result alone. Eight-view functional, CPU, lifecycle, persistence, DPI and comparative Edge gates remain as previously recorded.

## Performance and startup interpretation

The sample’s 1,901 ms launch-to-native-view-ready value was collected for one four-view launch with fresh disposable roots. It is not a ten-sample cold-start result and must not replace the historical ten-launch requirement. The existing four-second cold-start criterion remains unmet by the previous 7/10 result (median 8,619 ms). This package does not claim a startup optimization or Full Technical GO.

Idle CPU and private bytes are reported separately from private working set. Four-view idle CPU averaged 0.0529% across the sampled intervals (maximum interval 0.781%); eight-view idle CPU averaged 0.2201% (maximum interval 2.577%). No active CPU workload or Edge comparison was run here. Those remain mandatory release gates.

## Capacity harness correction

The metrics helper previously rejected view counts above four before reaching the already supported F4 review launch path. Its internal disposable-root bound now permits 1–8 and uses the required unique `run-*` root for 8-view review mode. Ordinary production `MAX_COLUMNS` remains four. Automated coverage verifies that an eight-view setup does not seed a workspace file and that the disposable roots are cleaned.

## Acceptance status

| Area | Status | Notes |
|---|---|---|
| Existing horizontal navigation source path | PASS — source review and retained F4 evidence | No production change required. |
| Alt+wheel native routing | DEFERRED | No supported option exposed by pinned Tauri/Wry; no unsupported workaround adopted. |
| Ordinary production capacity | PASS — unchanged | Four-column limit preserved. |
| Four-view private-working-set threshold | PASS — fresh disposable run | Peak 264,716,288 B after 300 s settling; 61 samples. |
| Four-view normal shutdown | INCONCLUSIVE | No verified close action reached the harness within its 30-second close window; family PIDs were present at timeout and absent in a later read-only query. No forced termination. |
| Eight-view idle resource run | PASS — exploratory only | Peak private working set 467,415,040 B after 300 s settling; 61 measurement samples; total working-set peak 1,430,470,656 B is reported separately. No eight-view threshold is defined. |
| Eight-view normal shutdown | PASS — one synthetic run | All original PID/creation-time family members absent 1,716 ms after normal close; run-exit trace and disposable-root cleanup verified. This does not close the broader one/two/four-view shutdown matrix. |
| Shell visual coherence, Light/Dark/System themes, display scaling and menus | PENDING — no new defect found on source review | This package made no shell redesign or visual change. Prior owner-approved UI direction is preserved; F7.1-specific theme/scale runtime review and owner feedback were not available. No screenshot artifact was captured. |
| Ten-sample cold-start criterion | NOT MET | Historical 7/10 median 8,619 ms; unchanged. |
| Active CPU and Edge comparison | PENDING | Not exercised in this package. |
| Owner product/UI review | PENDING | Owner is unavailable; no F7.1 owner acceptance claim. |
| Automated regression suite | PASS — agent-run | `cargo test --locked --offline`: 69 application tests + 2 metrics tests passed; `node --test tests/web/*.test.cjs`: 13/13 passed; `cargo fmt --all -- --check` and `git diff --check` passed. |
| Windows release build | PASS — agent-run | `target/f7_1_review/release/polydeck-plus.exe` and sibling `phase_c_metrics.exe` built with `--release --locked --offline`. |
| Full Technical GO / Product GO | NOT ACHIEVED | All outstanding Windows release gates remain mandatory. |

## Build and launch

Release executable: `target/f7_1_review/release/polydeck-plus.exe`.

Normal product-mode launch from the repository root:

```powershell
& .\target\f7_1_review\release\polydeck-plus.exe
```

Fresh isolated synthetic review mode (default two columns; choose 1–8):

```powershell
& .\scripts\run_f7_1_review.ps1 -InitialColumns 2
```

The review script creates unique roots below ignored `target/f7_1_review/runs/run-*`, uses bundled synthetic fixture pages and leaves `LOCALAPPDATA` unchanged.

## Remaining release gates

Retain the original startup median, active CPU, Edge comparison, shutdown/process cleanup, duplicate-instance, security, workspace migration, long-running stability, dependency audit, login persistence, custom-feed and owner product checks. Keep RSS disabled. F3 remains deferred. F7.2 and Android work were not started.
