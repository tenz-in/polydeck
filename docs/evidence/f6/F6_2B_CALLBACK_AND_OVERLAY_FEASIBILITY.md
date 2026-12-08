# F6.2B — Callback Lifecycle and Native Overlay Feasibility

**Baseline:** `528fc4b`  
**Status:** isolated feasibility work only; production Feed Rewind remains unauthorized.

## Summary

The callback path now retains a single global DevTools request lease across asynchronous Tauri dispatch and the actual WebView2 completion callback. A Rust wait timeout does not release the lease. If the callback does not arrive, later Rewind requests remain disabled until process exit. This is a fail-closed source correction with synthetic fault-injection coverage, not proof of native callback completion or controller-destruction behavior.

A separate Windows-only native-overlay executable is implemented and release-buildable. It creates four local fixture WebViews and a native `WS_EX_LAYERED | WS_EX_NOACTIVATE` child window for the selected column. The overlay uses the supplied clock GIF, a 45% black scrim, text/intensity, and a native Cancel hit target. It has not been run interactively in this environment. Actual WebView2 stacking, alpha composition, pointer behavior, DPI, resize/movement and cleanup therefore remain pending.

Track A and Track B remain independent. Neither is approved for production integration.

## Track A — bounded callback lifecycle

### Root cause and correction

Review of the pinned Tauri 2.13.0 implementation showed that `Webview::with_webview` sends a `WithWebview` message to the runtime event loop and returns after queueing it. It does not synchronously report the result of the closure. The previous probe checked a flag that could only be set from inside that later closure, then treated the expected not-yet-run state as a DevTools dispatch failure and released its lease.

The probe now separates the two outcomes:

1. Failure to queue `with_webview` releases the reserved lease and returns an error.
2. Once queued, the UI-thread closure submits the COM DevTools call. A submission error releases the lease and sends an error through the result channel.
3. A successful COM submission leaves the lease held until the actual completion callback releases it.
4. The one-second Rust wait timeout returns without releasing the lease. A missing callback therefore blocks retries for the rest of the process lifetime.

The completion callback captures only the gate and a one-shot result sender. It does not retain `ProbeState`, Tauri windows, WebViews or other application-owned state. Operation IDs and per-view navigation generations are checked before accepting results; same-URL navigation is distinguished by generation. Cancellation, target loss and shutdown stop dispatching later calls.

### Tests

`cargo test --offline --manifest-path spikes/f6_2a_isolated_world_probe/Cargo.toml --target-dir target/f6_2a_isolated_world_probe` passed **9/9** tests. They cover the bounded script/intensities, delayed completion, timeout/missing callback, rapid retry rejection, cancellation/shutdown state, same-URL generation changes, stale operation results, target destruction, and a worker deadline without an indefinite join.

The root application regression suite also passed with `cargo test --offline`: 59 Polydeck tests passed, the existing metrics test passed, and the runtime-launcher target contains no unit tests.

These are deterministic state/fault-injection tests. They do not drive a real WebView2 callback, verify COM callback release, or demonstrate shutdown after a native callback that never completes.

### Track A result

| Check | Result |
|---|---|
| At most one outstanding request in the controller | **PASS — implementation/source** |
| Timeout is not treated as cancellation; retry blocked | **PASS — implementation and unit test** |
| Callback cannot reach application state | **PASS — source review** |
| Operation/navigation identities and stale result rejection | **PASS — source and unit tests** |
| Cancellation stops subsequent dispatch | **PASS — source/state tests** |
| Runtime UI message-pump responsiveness | **PENDING — native runtime** |
| Native callback delayed/missing/recovered behavior | **PENDING — native runtime** |
| Release of request ownership on confirmed controller destruction | **PENDING** — no destruction signal is currently wired; the controller is not treated as destroyed merely because a timeout elapsed |
| Active-operation shutdown and WebView2 process cleanup | **PENDING — native runtime** |
| Production/live-site use | **NOT AUTHORIZED** |

**Track A recommendation: CONDITIONAL / NOT READY.** The unsafe premature timeout-release path is corrected, but native callback and controller teardown evidence is still required before any production use.

## Track B — separate native column overlay

### Prototype

Location: [`spikes/f6_2b_overlay_probe`](../../../spikes/f6_2b_overlay_probe/README.md)

The isolated prototype contains four bundled synthetic documents, each with a distinct profile directory beneath an explicitly required disposable root. It has no external navigation, Tauri invoke commands, website host objects or production dependencies. Synthetic runs issue a fixed, bounded number of fixture-only root scroll calls independently of the unresolved DevTools callback path.

The overlay is a separate native layered child HWND, not a shell HTML layer or website-injected control. It draws the owner-provided animated GIF at 64 logical pixels, a 45% black scrim, centered “Rewinding…” and intensity labels, and a Cancel button. `WS_EX_NOACTIVATE` and `WM_MOUSEACTIVATE/MA_NOACTIVATE` are used to preserve focus; the click target sets the native cancellation flag. The worker hides the surface after it stops. Escape was not added; native menu Cancel is available.

The overlay is positioned from the selected column rectangle. Window move, resize and scale-change events update its geometry and scale; horizontal Previous/Next changes exercise column-local placement. Startup diagnostics enumerate sibling HWND z-order and record the overlay's index, rather than assuming the overlay was created successfully means it is topmost. These records have not yet been captured from a host run.

Windows documents child layered windows beginning with Windows 8 and per-pixel alpha through [`WS_EX_LAYERED`](https://learn.microsoft.com/en-us/windows/win32/winmsg/extended-window-styles) and [`UpdateLayeredWindow`](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-updatelayeredwindow). Those platform capabilities do not guarantee the z-order or composition behavior of a Wry/WebView2 child-window arrangement; only the runtime test can establish that. The prototype uses no blur because reliable native blur over the WebView surface has not been established.

### Build and automated results

- `cargo test --offline --manifest-path spikes/f6_2b_overlay_probe/Cargo.toml --target-dir target/f6_2b_overlay_probe`: **PASS, 1/1** bounded-intensity test.
- Release build: **PASS** at `target/f6_2b_overlay_probe/release/polydeck-f6-2b-native-overlay-probe.exe`.
- The probe adds a separate spike lockfile only; the production `Cargo.toml` and `Cargo.lock` are unchanged.
- No screenshot or runtime trace is claimed from this agent session.

### Track B result

| Check | Result |
|---|---|
| Layered native child-window prototype compiles | **PASS — release build** |
| Bundled synthetic-only content and isolated disposable profiles | **PASS — source/build configuration** |
| Target-only geometry and scale update path | **PASS — source; runtime pending** |
| Actual z-order above native WebView2 composition | **PENDING — host visual run** |
| Alpha blending / 45% dim appearance | **PENDING — host visual run** |
| GIF animation and reduced-motion behavior | **PENDING — host visual run** |
| Cancel click, cancellation visibility, neighboring interaction and focus | **PENDING — host visual run** |
| Resize, horizontal movement, DPI, clipping and teardown | **PENDING — host visual run** |
| Screenshot and JSONL runtime trace | **PENDING — owner/host run** |

**Track B recommendation: CONDITIONAL GO for owner-run synthetic prototype validation only.** Do not integrate it into Polydeck until its native runtime behavior has been observed and accepted.

## Reproduction on a normal Windows host

From the repository root, launch with a new, disposable profile root:

```powershell
$root = Join-Path (Resolve-Path '.').Path ("target\f6_2b_overlay_probe\owner-run-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $root | Out-Null
cargo run --release --offline --manifest-path spikes/f6_2b_overlay_probe/Cargo.toml --target-dir target/f6_2b_overlay_probe -- --user-data-root $root
```

Use the native menu to select each synthetic target and start an intensity. Verify that only the target column is dimmed, the surface stays above WebView2, Cancel works without taking focus, and adjacent columns remain independently usable. Resize and move the window, change horizontal segments, test the machine's display scaling and reduced-motion preference, then close normally. The trace path is `$root\f6-2b-overlay-runtime.jsonl`. The trace must contain a measured `overlay_z_index=0` before treating sibling ordering as evidence; visual confirmation is still required for composition and alpha.

## Gate

F6.2B closes with implementation and automated-test evidence for the callback lease correction and a compiled native overlay prototype. Runtime prerequisites remain **PENDING**. No public or authenticated websites were opened, no production source/capabilities/dependencies were changed, and no Feed Rewind mechanism is approved for production.
