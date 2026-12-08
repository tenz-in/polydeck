# F6.2B — Callback Lifecycle and Native Overlay Feasibility

**Baseline:** `528fc4b`  
**Status:** isolated synthetic feasibility work only; production Feed Rewind remains unauthorized.

## Startup follow-up — 2026-12-08

The owner reported an immediate exit/crash from the release prototype. A bounded diagnosis found no repeatable application startup failure: a monitored launch from a different working directory stayed alive for at least 12 seconds and completed four synthetic WebView2 creations, layered overlay/GIF initialization (91 frames), layout, and menu attachment. The incomplete direct-launch trace produced by the agent command harness is inconclusive because detached GUI processes are not reliably retained after the parent command returns. The initial source weakness was that release errors were written only to `eprintln!`, which is invisible in the Windows GUI subsystem, and the trace did not identify the exact Wry child creation stage.

The probe now displays startup errors, logs process ID and finer profile/builder/`add_child` stages, reports the exact setup failure stage, records GIF presence/frame count, and logs a privacy-minimal panic marker. The fresh-root PowerShell launcher was tested end to end: it displayed all synthetic fixture columns, returned process exit code 0 after a normal Alt+F4 close, and printed the trace ending in `exit=normal`. See [F6_2B_STARTUP_FIX.md](F6_2B_STARTUP_FIX.md) and [sanitized startup trace](F6_2B_STARTUP_TRACE.txt). Release tests pass 3/3 and the release executable rebuilds. Owner review and WebView2 process-family cleanup remain **PENDING**. The reported owner's original command and exit code are still unavailable, so that specific failure is not conclusively attributed. No production code or security boundary changed.

## Current evidence update — 2026-12-08

This update supersedes only the runtime-pending statements below where it records new evidence. Earlier failures and the original baseline remain part of the history.

- **Owner-reported:** the owner says the isolated-world scrolling prototype works wonderfully. This is recorded as positive functional feedback, not as a substitute for diagnostic artifacts or a claim about external websites.
- **Agent-verified WebView2 runtime:** the bundled hostile synthetic page produced `page_global_absent=true`, `dom_shared=true`, and `page_patch_calls=0`. Five Soft steps moved 2,130 CSS px with 5/5 callbacks returned; a separate Extreme run completed 60 calls and 25,560 CSS px. No page text, live service, authenticated profile, or personal content was used. Sanitized records are in [F6_2B_RUNTIME_TRACE.txt](F6_2B_RUNTIME_TRACE.txt).
- **Track A:** a single controller-wide callback lease prevents overlap across targets. A timeout does not release it; missing completion remains fail-closed. Existing fault-injection tests cover delayed/missing completion and shutdown state, and a new test asserts that a second target cannot dispatch while the first request is unresolved. Normal synthetic runtime callbacks completed. Recovery after confirmed controller destruction and actual shutdown with a deliberately unresolved native COM request remain **PENDING**; the change bounds concurrency rather than pretending to cancel a native request.
- **Track B:** the custom layered-child HWND path did not create reliably in this Tauri host. The isolated prototype now uses a built-in `STATIC`-class, owned, non-activating top-level layered popup with `UpdateLayeredWindow`, clipped to the owner client area and positioned over the selected column rectangle. Visual runtime inspection showed it above the target WebView only, with the supplied clock, dimming, labels, and Cancel action. The neighboring WebView remained independently scrollable during the overlay. Actual Cancel hid it; a bounded completion run also hid it. The application window closed normally.
- **Overlay correction:** the timer originally restarted the fade timestamp on every tick after cancellation/expiry, preventing it from reaching the hide condition. The transition now begins once; two unit tests protect the one-shot transition logic.
- **Regression results:** the root application suite passed (59 app tests and one metrics test; the launcher target has zero unit tests), the isolated-world callback suite passed **10/10**, and the overlay suite passed **3/3**. The overlay release build succeeded at `target/f6_2b_overlay_probe/release/polydeck-f6-2b-native-overlay-probe.exe`. No production dependency or source change was made.
- **Runtime limits:** 150% scaling was exercised. Native resize, horizontal movement while active, multi-monitor edge placement, keyboard/focus restoration, reduced-motion behavior, clock animation over time, and process-family cleanup are **PENDING**. The screenshot was viewed in the computer-use session but is not archived as a repository image; no personal page was present.

The evidence supports continuing this owner-prioritized feature through bounded implementation steps. It does **not** authorize production integration or external-site execution. Avoid another broad feasibility cycle: address the specific remaining safety/runtime checks, then bring the production-scope decision back to the owner.

## Functional stabilization update — 2026-12-08

The owner reported that the updated executable started but Rewind did not move the page. Source tracing confirmed two contributing defects in the F6.2B prototype: its menu operation called `window.scrollBy` in the website's main JavaScript world, and counted any successful `.eval()` dispatch as a completed movement without measuring the resulting scroll position. The synthetic first fixture intentionally replaces that main-world function with a no-op, so the previous operation could display the overlay, log completion and leave the document stationary. The separate `--overlay-demo-on-start` path was also an overlay-only 30-second timer and did not scroll at all.

The prototype now combines the F6.1B/F6.2A isolated-world scroll path with the native column overlay. It creates a WebView2 isolated world using the host DevTools protocol, validates the main-frame/context IDs and numeric results, and calls one fixed bounded root-document scroll function per request. A single-flight gate remains held until actual callback completion; a Rust timeout does not release it. Rewind checks measured `scrollY` deltas and logs the target column, intensity, requested/measured CSS pixels, callback duration, operation result and privacy-safe isolation assertions. User cancellation, target change, navigation and shutdown stop subsequent dispatch. The overlay stays visible until the worker exits and is hidden for completion, cancellation, end-of-content or an error. The demo-on-start flag now starts an actual bounded Strong operation on synthetic column 1 after the bundled page signals readiness.

No production application code, capabilities or website behavior changed. All four WebViews continue to use distinct profiles under the required disposable root, external navigation remains blocked, and DevTools remains disabled in the WebView UI. This is isolated synthetic evidence only; live websites and production Feed Rewind remain unauthorized. The nested-scroll fixture remains intentionally unsupported: root scrolling ends safely with `end-of-content` when the document root cannot move.

| Check | Result |
|---|---|
| Root cause identified: main-world function was patched and movement was not measured | **PASS — source and fixture evidence** |
| Previously working isolated-world primitive reused | **PASS — same WebView2 host-CDP approach as F6.2A** |
| Page-global separation and hostile main-world no-op preserved | **PASS — synthetic WebView2 runtime, `page_global_absent=true`, `dom_shared=true`, patch calls 0** |
| Combined native overlay + actual document movement | **PASS — menu-triggered Strong run, 30 calls / 22,200 CSS px; Extreme run, 60 calls / 44,400 CSS px** |
| Animated clock and native overlay Cancel hit | **PASS — runtime animation observed; final rebuilt release button cancellation recorded 44 calls / 32,560 CSS px** |
| Neighboring view remains visible and undimmed | **PASS — visual runtime observation** |
| Neighboring view actively scrolled during Rewind | **PENDING in this stabilization run** |
| Single-flight callback ownership and bounded steps retained | **PASS — implementation and regression test** |
| Build/test regression | **PASS — 5/5 release tests, final release build, disposable launcher close exit 0** |
| External websites / authenticated profiles | **NOT TESTED; remains unauthorized** |

The three earlier synthetic overlay/menu tests are superseded by combined-operation runtime results in the stabilization package. The previous callback/overlay prototype evidence above remains historically valid for its separate tracks.

### Combined functional stabilization (2026-12-08)

The end-to-end menu → selected native view → bounded isolated-world scrolling → target-column overlay → cancel/finish path is now **PASS on synthetic Windows runtime**. See [F6_2B_FUNCTIONAL_STABILIZATION.md](F6_2B_FUNCTIONAL_STABILIZATION.md) for the root causes, measurements, current limitations and exact launcher. A privacy-safe excerpt of the numeric runtime trace is in [F6_2B_FUNCTIONAL_TRACE.txt](F6_2B_FUNCTIONAL_TRACE.txt). The combined result does not authorize production integration or public website testing; focus, active resize/viewport movement, mixed-monitor placement, reduced motion and process-family cleanup remain pending.

## Baseline report (historical; current status is above)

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

`cargo test --offline --manifest-path spikes/f6_2a_isolated_world_probe/Cargo.toml --target-dir target/f6_2a_isolated_world_probe` passed **10/10** tests. They cover bounded script/intensities, delayed completion, timeout/missing callback, rapid retry rejection, cross-target single-flight behavior, cancellation/shutdown state, same-URL generation changes, stale operation results, target destruction, and a worker deadline without an indefinite join.

The root application regression suite also passed with `cargo test --offline`: **59 Polydeck tests** and **one metrics test** passed; the runtime-launcher target contains zero unit tests.

These are deterministic state/fault-injection tests. They do not drive a real WebView2 callback, verify COM callback release, or demonstrate shutdown after a native callback that never completes.

### Track A result

| Check | Result |
|---|---|
| At most one outstanding request in the controller | **PASS — implementation/source** |
| Timeout is not treated as cancellation; retry blocked | **PASS — implementation and unit test** |
| Callback cannot reach application state | **PASS — source review** |
| Operation/navigation identities and stale result rejection | **PASS — source and unit tests** |
| Cancellation stops subsequent dispatch | **PASS — source/state tests** |
| Normal native completion callback behavior | **PASS — agent-verified synthetic WebView2 run**; all calls in the reported 5-call and 60-call runs completed |
| Native delayed/missing callback recovery | **PENDING — no native fault injection**; deterministic simulated tests pass and remain fail-closed |
| Release of request ownership on confirmed controller destruction | **PENDING** — no destruction signal is currently wired; the controller is not treated as destroyed merely because a timeout elapsed |
| Active-operation shutdown and WebView2 process cleanup | **PENDING — native runtime** |
| Production/live-site use | **NOT AUTHORIZED** |

**Track A recommendation: CONDITIONAL — continue bounded work.** The unsafe premature timeout-release path is corrected and actual normal callback completion is observed. A missing callback remains fail-closed; controller destruction and shutdown with a genuinely unresolved COM call remain pending. This is not production authorization.

## Track B — separate native column overlay

### Prototype

Location: [`spikes/f6_2b_overlay_probe`](../../../spikes/f6_2b_overlay_probe/README.md)

The isolated prototype contains four bundled synthetic documents, each with a distinct profile directory beneath an explicitly required disposable root. It has no external navigation, Tauri invoke commands, website host objects or production dependencies. Synthetic runs issue a fixed, bounded number of fixture-only root scroll calls independently of the unresolved DevTools callback path.

The overlay is a separate owned non-activating layered popup, not a shell HTML layer or website-injected control. It draws the owner-provided GIF at 64 logical pixels, a 45% black scrim, centered “Rewinding…” and intensity labels, and a Cancel hit target. `WS_EX_NOACTIVATE` and `WM_MOUSEACTIVATE/MA_NOACTIVATE` are used; runtime focus restoration is not yet asserted. The worker hides the surface after it stops. Escape was not added; native menu Cancel is available.

The overlay is positioned from the selected column rectangle and clipped to the owner client area. Window move, resize and scale-change events update its geometry and scale; horizontal Previous/Next placement is implemented but not runtime-validated while visible. Owner-child enumeration does not include this top-level owned popup; the current trace marks native z-order as not enumerated, and direct visual observation supplies the stacking evidence.

Windows documents child layered windows beginning with Windows 8 and per-pixel alpha through [`WS_EX_LAYERED`](https://learn.microsoft.com/en-us/windows/win32/winmsg/extended-window-styles) and [`UpdateLayeredWindow`](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-updatelayeredwindow). Those platform capabilities do not guarantee the z-order or composition behavior of a Wry/WebView2 child-window arrangement; only the runtime test can establish that. The prototype uses no blur because reliable native blur over the WebView surface has not been established.

### Build and automated results

- `cargo test --offline --manifest-path spikes/f6_2b_overlay_probe/Cargo.toml --target-dir target/f6_2b_overlay_probe`: **PASS, 3/3**, covering bounded intensity and the one-shot fade/cancellation transition.
- `cargo build --release --offline --manifest-path spikes/f6_2b_overlay_probe/Cargo.toml --target-dir target/f6_2b_overlay_probe`: **PASS** at `target/f6_2b_overlay_probe/release/polydeck-f6-2b-native-overlay-probe.exe`.
- The probe adds a separate spike lockfile only; the production `Cargo.toml` and `Cargo.lock` are unchanged.
- Sanitized agent runtime measurements and event records are in [F6_2B_RUNTIME_TRACE.txt](F6_2B_RUNTIME_TRACE.txt). The interactive screenshot was visually inspected but not archived in the repository.

### Track B result

| Check | Result |
|---|---|
| Owned layered popup creates and renders | **PASS — Windows runtime** |
| Bundled synthetic-only content and isolated disposable profiles | **PASS — source/build configuration** |
| Target-only placement above actual WebView2 surface | **PASS — visually observed in synthetic runtime** |
| Alpha blending / restrained dark scrim | **PASS — visually observed; exact opacity not measured photometrically** |
| Cancel click and hide after cancellation | **PASS — native click and sanitized trace** |
| Neighboring WebView interaction | **PASS — independent scroll observed while overlay was visible** |
| Bounded completion and hide | **PASS — synthetic runtime** |
| 150% scale | **PASS — runtime layout record** |
| GIF frame progression and reduced-motion preference | **PENDING — not separately asserted** |
| Exact focus restoration, resize, horizontal movement, clipping at edges, mixed-monitor placement, and process-family cleanup | **PENDING — not all exercised** |
| Sanitized JSONL evidence | **PASS — repository trace**; screenshot was inspected but not archived |

**Track B recommendation: CONDITIONAL GO to owner review.** The core native surface behavior has actual synthetic runtime evidence. Keep the remaining geometry/accessibility cases pending; no production integration is authorized.

## Reproduction on a normal Windows host

From the repository root, launch with a new, disposable profile root:

```powershell
$root = Join-Path (Resolve-Path '.').Path ("target\f6_2b_overlay_probe\owner-run-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $root | Out-Null
cargo run --release --offline --manifest-path spikes/f6_2b_overlay_probe/Cargo.toml --target-dir target/f6_2b_overlay_probe -- --user-data-root $root
```

Use the native menu to select each synthetic target and start an intensity. Verify that only the target column is dimmed, the surface stays above WebView2, Cancel works without taking focus, and adjacent columns remain independently usable. Resize and move the window, change horizontal segments, test the machine's display scaling and reduced-motion preference, then close normally. The trace path is `$root\f6-2b-overlay-runtime.jsonl`. Expected setup evidence includes `overlay_surface=owned-nonactivating-layered-popup overlay_native_z_order=not-enumerated`; owner-child enumeration does not measure an owned top-level popup's relation to WebViews. Verify stacking, clipping, and alpha visually.

## Gate

F6.2B reaches its review gate with the callback single-flight correction, simulated fault tests, actual normal WebView2 callback completion, and a synthetic native overlay runtime that demonstrated target-only stacking, cancellation, neighbor interaction, bounded completion, and 150% scaling. Focus restoration, dynamic geometry transitions, reduced-motion/animation assertions, shutdown with an unresolved native callback, and process-family cleanup remain **PENDING**. No public or authenticated websites were opened. Production source, capabilities, and dependencies remain unchanged; production Feed Rewind is not authorized.
