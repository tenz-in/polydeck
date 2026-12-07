# F4.2B — Extended Workspace Production Implementation

**Review state:** implementation and source tests complete; native interaction, resource, and lifecycle acceptance remains pending.
**Baseline:** owner-authorized F4.2B request, continuing from `a35527f`.
**Build:** `target/release/polydeck-plus.exe` (release profile, offline dependency resolution).

## Scope delivered

- Rust remains authoritative for native child-WebView rectangles. It calculates a virtual horizontal extent and offset, uses common device-pixel-rounded edges, then converts those edges back to logical coordinates. The shell receives the same per-column rectangles for headers and dividers.
- Four columns retain the prior proportional, edge-to-edge layout when all columns fit. If the minimum width is needed, native views are positioned in a virtual row and clipped at the parent window edges. Horizontally scrolling changes bounds only; it does not navigate, reload, close, recreate, or change the selected column.
- The existing 900-logical-pixel narrow mode and manual focus mode continue to show one full-width view. Their prior horizontal anchor remains stored and is used when returning to the wide workspace.
- When overflow exists, a compact horizontal range control and Previous/Next viewport buttons appear beneath the column headers. The range control is keyboard-operable and its thumb is sized from viewport/content proportions. Scrolling does not change selection; selecting a column reveals it, and adding/restoring a column selects and reveals it.
- Viewport state persists per workspace as a stable column ID plus an intra-column fraction. Version 1–3 JSON upgrades to version 4 with a default viewport anchor; the existing atomic writer remains in use. Validation rejects non-finite/out-of-range fractions and anchors outside the workspace. No authentication material is included.
- The production cap remains four in `main.rs` and the versioned workspace validator. An eight-view evaluation mode is opt-in, starts only from synthetic local fixture content, requires explicit disposable configuration and profile roots, bypasses loading and writing persistent workspace configuration, and does not retain inactive view caches. It cannot raise the ordinary product limit.
- The evaluation mode uses the existing stable IDs and native views. Workspace switching still releases the outgoing workspace after creating the destination; its transient peak is bounded by the existing four-view production cap per workspace (up to eight site views during a four-to-four switch), not an accumulating cache.
- The approved future Alt+mouse-wheel gesture remains unimplemented. F4.1 found no safe input route in the pinned host stack; the scrollbar and Previous/Next controls do not claim to satisfy it.

## Implementation evidence

| Check | Result | Evidence / limitation |
|---|---|---|
| Four-column no-overflow layout | PASS — automated geometry test | Existing proportional layout retained; adjacent edges match at 125% scale. |
| Eight-view evaluation geometry | PASS — automated geometry test | Eight live rectangles receive a bounded virtual extent and common edges at 150% scale. |
| Scroll does not select | PASS — automated state test | Offset movement leaves selected stable column unchanged and stores an anchor. |
| Narrow mode and return | PASS — automated state test | Only selected column is visible below 900 logical px; saved wide viewport anchor remains intact. |
| Config v3 migration | PASS — automated test | Missing viewport state migrates to version 4 default without changing existing layout fields. |
| Invalid viewport state | PASS — automated validation test | Missing column anchor and non-finite fraction are rejected. |
| Native four/eight-window render, visual alignment and mouse drag | PENDING / INCONCLUSIVE | The release process recorded shell creation, all eight local WebView initializations, initial geometry, and local fixture content-ready stages. The Windows UI bridge did not expose a Polydeck window. No visual geometry or physical pointer interaction is claimed. |
| Document-generation markers / no reload during scroll | PENDING | Production site documents do not expose test-generation markers. The code path only calls child-view bounds/visibility APIs, but runtime state preservation still needs an instrumented fixture run. |
| Restart persistence and workspace switching | PENDING | Serialization, migration, and anchor validation are tested; application restart and multiple workspace runtime restoration were not observable in this host run. |
| 100%/125%/150% DPI, resize, focus and clipping matrix | PENDING | Shared-edge arithmetic is unit-tested; native rendering at these scales is not validated. |
| Settled memory, CPU and lifecycle | PENDING | No trustworthy process-family attribution was available for the attempted UI session; do not infer resource acceptance from startup data. |
| Full comparative Edge benchmark | DEFERRED / PENDING | Retained as a mandatory F4/D6 technical acceptance requirement using equivalent workload and viewing arrangements. |
| Alt+wheel | PENDING | No safe supported route was established; future input remains unchanged. |

## Focused host launch observation

The release build was started with `--phase-f4-eval-eight-columns` and explicit disposable config, profile, cache, and diagnostics roots under the ignored `target/f4_2b_runtime` directory. It bypassed any existing workspace file and used the bundled local `site-probe.html` fixture. The startup trace recorded native window creation at 64 ms, shell initialization at 606 ms, eight website WebView initializations through 2,383 ms, geometry application/native-view readiness at 2,430 ms, and all eight local fixture documents ready by 3,659 ms. These are one-run startup stages, not a benchmark.

Sanitized stage data is in [F4_2B_EIGHT_VIEW_STARTUP_STAGES.csv](F4_2B_EIGHT_VIEW_STARTUP_STAGES.csv). To reproduce on a normal Windows host, from the repository root run:

```powershell
$root = Join-Path (Get-Location) 'target\f4_2b_runtime_host'
$exe = (Resolve-Path 'target\release\polydeck-plus.exe').Path
& $exe --phase-f4-eval-eight-columns `
  --phase-d-test-config-root (Join-Path $root 'config') `
  --phase-d-test-profile-root (Join-Path $root 'profiles') `
  --phase-d-test-rss-cache-root (Join-Path $root 'rss-cache') `
  --phase-d-test-diagnostics-root (Join-Path $root 'diagnostics') `
  --phase-c-native-views 8 --phase-d1-window-width 1200
```

This is an isolated local-fixture evaluation; do not replace the roots with the owner's normal app-data or browser-profile folders. To compare four views, omit `--phase-f4-eval-eight-columns` and use `--phase-c-native-views 4` with fresh disposable roots.

The visible-window helper did not enumerate a Polydeck window. The application PID was present at an early poll and absent later; no normal close/exit marker or complete descendant attribution was available. The profiles and logs are retained under ignored `target/` paths because safe WebView2-family cleanup could not be established. No unrelated browser process was terminated and no user profile/configuration was read or modified.

## Verification run

- `cargo test --offline`: all 36 application tests and the measurement utility test pass (37 total); the launcher target has 0 tests.
- `node --check web/app.js`: passed.
- `cargo build --release --offline --bin polydeck-plus`: passed.
- Dependency graph and capabilities were not changed. No website CSS/JavaScript injection, RSS enablement, Alt+wheel hook, or authentication-profile change was introduced.

## Review decision

F4.2B source implementation is ready for owner review, but this is **not** evidence of full F4 acceptance. Production remains capped at four. Eight columns are available only through the disposable evaluation flag. Physical scrollbar drag, visual header/native geometry, live-WebView state retention, persistence across runtime restart, settled eight-view resource usage, process-family cleanup, and Alt+wheel remain pending. Do not raise the production cap or proceed to later packages on this report alone.
