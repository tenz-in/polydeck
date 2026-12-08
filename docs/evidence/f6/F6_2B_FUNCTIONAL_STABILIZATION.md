# F6.2B — Functional Stabilization

**Baseline:** `7d5f6e0`  
**Runtime:** Windows release build, synthetic fixtures only  
**Production Feed Rewind:** not authorized

## Root causes

Three concrete integration defects explained the non-working experience:

1. The operation used `window.scrollBy()` in the page's main JavaScript world. Synthetic fixture 1 deliberately replaces that function with a no-op. The code counted successful dispatch as success without measuring movement, so the overlay could complete while the page stayed still. The startup demo flag also showed an overlay-only timer rather than performing a scroll.
2. The menu was attached to a specific Tauri window, but the event callback was registered app-wide. In the pinned Tauri version, the window-owned menu needs its window event handler. The menu visibly opened but its selection did not start an operation.
3. Selecting an off-screen fixture column could leave the overlay at its previous rectangle. Starting Rewind could then show that stale rectangle over another view.

## Corrections

- Reused the successful F6.1B/F6.2A WebView2 host-CDP isolated-world mechanism. The prototype validates frame/context identity, numeric return values, actual `scrollY` movement, a single outstanding callback, per-view navigation generation and cancellation before dispatching the next bounded step.
- Bound menu handling to the owning Tauri window. The menu selection now reaches the operation controller.
- Selecting a target reveals its column in the horizontal viewport. The overlay is repositioned from that target's current native bounds before it is shown. A unit test covers first, middle and last-column offsets.
- The native Cancel button now explicitly captures the pointer between button-down and button-up and records whether its hit target was received. Native-menu cancellation remains available as a second cancellation route.
- `--rewind-demo-on-start` now starts a real bounded Strong scroll after the synthetic page is ready. The legacy `--overlay-demo-on-start` is retained as its alias.
- Finish diagnostics distinguish cancellation, shutdown, navigation-generation change, target change and other stale-operation results.

## Runtime evidence

The release harness ran through the repository's disposable-root PowerShell launcher. Each run created four fixture-only profile directories beneath a fresh `target` run root; no production Polydeck or Edge profile was used.

| Scenario | Result |
|---|---|
| Native menu selection to Strong operation on column 1 | **PASS — menu event reached the window handler** |
| Isolated world against the fixture's main-world no-op | **PASS — `page_global_absent=true`, `dom_shared=true`, `main_world_patch_calls=0`** |
| Strong root scroll | **PASS — 30 calls moved 22,200 CSS px; measured `scrollY` increased 740 px per call; 5,402 ms total** |
| Extreme root scroll on column 4 | **PASS — 60 calls moved 44,400 CSS px; 11,577 ms total** |
| Target/overlay alignment for off-screen column 4 | **PASS — target selection moved the viewport to offset 500 logical px; screenshot showed only column 4 dimmed, with its neighbors visible** |
| Animated clock | **PASS — successive runtime screenshots showed different GIF hands/frames; bundled asset has 91 frames** |
| Overlay Cancel button in the final rebuilt executable | **PASS — pointer capture and hit-target flag recorded; operation stopped after 44 calls / 32,560 CSS px, `outcome=cancelled`, elapsed 8,917 ms** |
| Native-menu Cancel | **PASS — active operation stopped after 44 calls / 32,560 CSS px** |
| Operation and overlay cleanup | **PASS — overlay disappeared after cancellation; normal Alt+F4 close returned launcher exit code 0 and `exit=normal`** |
| Regression tests | **PASS — 5/5 release tests** |

The cancellation evidence is from an agent-executed Windows UI run against the final rebuilt executable. The native menu cancellation route was also separately observed in the preceding disposable runtime.

The UI showed the target column dimmed above its native WebView while other columns remained undimmed and visible. The prototype's fixed root-document scroll function moved actual synthetic content. No external website, social account, production profile, or personal configuration was opened. No screenshot was copied to the repository because the desktop capture included unrelated desktop content outside the application window.

## Evidence and limitations

Sanitized runtime excerpts are in [F6_2B_FUNCTIONAL_TRACE.txt](F6_2B_FUNCTIONAL_TRACE.txt). Full detailed logs, including per-step numeric movement, remain in ignored disposable run roots under `target/f6_2b_overlay_probe/owner-runs/`.

| Check | Status |
|---|---|
| End-to-end menu → target → isolated scroll → overlay → completion | **PASS — synthetic Windows runtime** |
| Native Cancel button and native-menu cancellation | **PASS — synthetic Windows runtime** |
| Target selection/reveal and overlay placement | **PASS — synthetic Windows runtime at 150% scale** |
| Neighboring view remains visible | **PASS — runtime visual observation** |
| Neighboring view actively scrolled during a live operation | **PENDING in this stabilization run**; prior feasibility evidence remains documented |
| Exact keyboard focus restoration, active resize/horizontal movement, mixed-monitor behavior, reduced-motion behavior | **PENDING** |
| Nested scroll containers | **UNSUPPORTED by design**; root-only scroll reports end-of-content when the root cannot move |
| Live Bluesky/Reddit, authenticated sessions, production integration | **NOT TESTED / NOT AUTHORIZED** |
| Full F6 / Windows release acceptance | **PENDING** |

The four non-production dependencies remain confined to the isolated spike manifest; the production app manifest, lockfile and Tauri capabilities were not changed. No new external-content privileges were added.

## Build and launch

Build:

```powershell
cargo build --release --offline --manifest-path spikes/f6_2b_overlay_probe/Cargo.toml --target-dir target/f6_2b_overlay_probe
```

Launch with a fresh disposable WebView2 profile root:

```powershell
& .\spikes\f6_2b_overlay_probe\run-overlay-probe.ps1
```

The exact release executable is `target/f6_2b_overlay_probe/release/polydeck-f6-2b-native-overlay-probe.exe`. To automatically start a real bounded Strong scroll on synthetic column 1, add `-RewindDemoOnStart` to the PowerShell command. The JSONL trace is written inside that run's disposable root.

F6.2B is ready for owner review of the combined synthetic behavior. No production Rewind integration or external-site execution is authorized by this report.
