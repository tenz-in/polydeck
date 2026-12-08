# F6.2A — Secure Feed Rewind Integration Review

## F6.2B runtime addendum — 2026-12-08

The earlier “runtime pending” rows below are historical at the time of the F6.2A baseline. The owner now reports that the isolated-world scrolling prototype works wonderfully. Independently, an agent-run WebView2 synthetic fixture recorded isolated JavaScript globals (`page_global_absent=true`), shared DOM (`dom_shared=true`), no call to the page-patched scroll function (`page_patch_calls=0`), and successful bounded scroll callbacks. See the [sanitized F6.2B runtime trace](F6_2B_RUNTIME_TRACE.txt) and updated [F6.2B report](F6_2B_CALLBACK_AND_OVERLAY_FEASIBILITY.md).

This confirms synthetic runtime feasibility only. No live Bluesky/Reddit page, authenticated profile, or production application integration is covered. The single-flight callback gate remains fail-closed if a native completion never arrives; confirmed controller-destruction recovery and shutdown with a pending native request remain pending.

**Baseline:** `d9d652e`
**Decision:** **NO-GO for production integration at this gate**
**Scope completed:** isolated Windows/WebView2 candidate compiled; production source and dependency graph unchanged
**F3:** deferred
**F7 release requirements:** retained

## Decision

The owner approved a narrow exception for fixed, user-triggered root-document scrolling, contingent on the listed security and runtime requirements. The exception does not authorize arbitrary external-page JavaScript execution. The isolated-world approach is a plausible way to avoid the most direct page-world monkey-patching issue, but its runtime behavior has not been demonstrated in this environment, and the candidate callback timeout does not cancel a pending WebView2 DevTools request. These are blockers, not presumed passes.

No production Feed Rewind action, capability, dependency, or external-page script execution was added. No Reddit or Bluesky page was opened. The synthetic fixture and disposable profile are the only intended test inputs.

## Security review

### Hostile page and main-world API patching

The F6.1B implementation invokes `window.scrollBy` in the page's main JavaScript world. A page can replace that function before the host call; the host may then get no movement or page-defined side effects. Numeric validation limits what the host accepts, but cannot establish that the main-world function called was the browser primitive. The synthetic F6.2A fixture replaces it with a harmless no-op to test this threat.

The isolated candidate uses WebView2's host-side `ICoreWebView2::CallDevToolsProtocolMethod` and the protocol sequence `Page.enable` → `Runtime.enable` → `Page.getFrameTree` → `Page.createIsolatedWorld` → `Runtime.evaluate` with an execution context ID and `returnByValue`. It requests `grantUniveralAccess=false`, uses a fixed world name, and generates only a numeric `window.scrollBy(0,N)` expression. Host-created expression text is not accepted from a page or UI caller. Microsoft documents the DevTools method as asynchronous; the protocol exposes isolated-world creation and context-targeted evaluation. The WebView2 API call is documented, while the CDP methods/protocol compatibility are a runtime dependency that must be verified against the installed WebView2 Runtime. [WebView2 `ICoreWebView2`](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2), [CDP Page domain](https://chromedevtools.github.io/devtools-protocol/tot/Page/), [CDP Runtime domain](https://chromedevtools.github.io/devtools-protocol/tot/Runtime/).

An isolated world separates JavaScript globals and built-in wrappers from the page world but shares the DOM. The page can still alter document state, layout and scroll position, so the host must validate each returned primitive numeric value and movement delta, fail closed on exceptions or unexpected results, and never treat DOM/page-derived values as trusted instructions. No page-to-host IPC or privileged command is involved. Runtime confirmation of global separation and immunity to the fixture's patched `window.scrollBy` is **PENDING**.

### Navigation generation and target identity

The candidate increments a host generation in Tauri's top-level navigation callback and checks it before and after each awaited scroll result. Same-URL reload is intended to increment the counter as a new navigation. A CDP execution context ID is document-scoped, so a destroyed context should reject a stale evaluation rather than transfer it to a replacement document. However, callback ordering between Tauri navigation notification, queued `with_webview` dispatch, DevTools completion, and WebView2 document replacement has not been tested. The prototype's numeric view index is not a production stable column ID. Production would need the immutable column ID plus native WebView label and captured navigation generation, with pre-dispatch and post-completion checks. Same-URL reload and queued-call race validation are **PENDING**.

### Result validation and execution bounds

The candidate validates frame IDs to a short ASCII allowlist, bounds execution-context IDs to positive 32-bit values, rejects CDP exceptions and non-numeric/non-finite/out-of-range results, and checks that movement is nonnegative and no larger than the requested step plus a small rendering tolerance. Intensities are fixed at 5/15/30/60 viewport heights. The harness caps viewport height at 4,096 CSS pixels, each step at 4,096, calls at 60, total operation at 35 seconds, callback wait at one second, and inserts only bounded pauses. These are source/build observations, not runtime acceptance.

### Callback lifecycle is not yet bounded end to end

`recv_timeout(1s)` returns the Rust worker after one second, but it does **not** cancel a DevTools command already accepted by WebView2. The completion handler retains its callback/channel until WebView2 completes or releases it. The current isolated harness drops the worker handle and releases the single-operation flag on timeout; repeated attempts could therefore overlap outstanding COM callbacks even though only one Rust operation is marked active. This fails the required demonstrable bounded outstanding-operation lifecycle. Production must not use this pattern. Before reconsideration, enforce at most one outstanding DevTools request per WebView/app for the full callback lifetime, retain cancellation state until completion, and demonstrate normal shutdown with an in-flight request; if WebView2 cannot guarantee completion, disable retry until the old callback is known complete and document the residual bounded lifetime.

Cancellation is cooperative between individual awaited calls. An already-dispatched DevTools call cannot be recalled by the current code. Explicit native Cancel, navigation, column destruction, workspace change, shutdown completion, Escape routing, focus preservation and cancellation latency have not been runtime-verified for the isolated-world candidate. They remain **PENDING**. No claim is made that website input universally cancels a run.

## Prototype and evidence

The isolated prototype is in [`spikes/f6_2a_isolated_world_probe`](../../../spikes/f6_2a_isolated_world_probe/README.md). It uses exact isolated-spike pins `tauri = 2.13.0` (`unstable` for child WebViews), `webview2-com = 0.39.1`, `windows = 0.62.2`, `serde_json = 1.0.154`, and build dependency `tauri-build = 2.8.0`. These are copied/isolated for the experiment; the root `Cargo.toml` and `Cargo.lock` are unchanged. No debugger port is enabled; WebView2 DevTools setting in the fixture is disabled, while the host API is used internally.

| Check | Status | Evidence / limitation |
|---|---|---|
| Isolated prototype source compiles against pinned bindings | PASS | Windows release build and tests are run for the isolated manifest; this proves type/API availability only. |
| Fixed intensities and generated expression bounds | PASS | Isolated unit tests cover 5/15/30/60 levels and reject zero/over-limit scroll steps. |
| Hostile page global separation; shared DOM; patched page `scrollBy` not invoked | PENDING | The fixture and diagnostic are implemented; no runtime record was produced in this environment. |
| Positive WebView2 movement in isolated world | PENDING | Requires the host run described in the probe README. |
| Same-URL reload/queued-call generation race | PENDING | Source checks exist; no isolated-world runtime race was captured. |
| Target identity validation against stable production column ID | PENDING | Production mapping is not part of the spike. |
| Cancellation, callback lifetime, focus and active-operation shutdown | FAIL / PENDING | Source review identifies that timeout does not cancel the outstanding COM callback. The rest require host runtime evidence. |
| Four intensities, dynamic content, end-of-content, independent targeting | PENDING | Existing F6.1B evidence applies only to main-world synthetic scrolling; it cannot be carried over as isolated-world proof. |
| Public unauthenticated Reddit and Bluesky root-page smoke tests | NOT RUN | Security gate has not passed. No public site was opened. |
| Adblock-enabled interaction, resource impact, process cleanup | PENDING | No production integration or active workload was run. |
| Production code/dependencies/capabilities changed | PASS — unchanged | `Cargo.toml`, `Cargo.lock`, app source and production capabilities remain unchanged. |

The agent-side UI bridge failed to provide a usable native-window state for this run. This is an environment limitation, not evidence that WebView2 CDP succeeded or failed. The previous F6.1B main-world trace remains historical evidence and is not counted as an isolated-world result. No screenshot is claimed for this candidate.

## Integration boundary if reopened

If the owner-host synthetic run passes and the callback lifecycle issue is resolved with evidence, a future reviewed implementation may add one native menu submenu per column: Soft (5), Medium (15), Strong (30), Extreme (60 viewport heights), plus a native Cancel Rewind item during activity. Rust must own one-operation state, immutable column ID, WebView label, navigation generation, distance, timing, call limit and cancellation. Root-document scrolling only. If no root movement occurs, stop and show concise feedback; do not scan/select nested elements. Cancel for navigation/reload, column removal, workspace switch, explicit cancellation and application shutdown. Escape support is only claimed after validating the existing native keyboard route. No toolbar control, history, post identity/content capture, external IPC, input hook, or access-control bypass.

Only after the synthetic isolation and lifecycle gate should the separately authorized smoke test use public unauthenticated Reddit and Bluesky pages with disposable profiles. It should record only origin classification, result type, numeric movement and timings, never URLs beyond approved origins or page content. If the provider/page's root document does not scroll, report that limitation; nested scrolling requires a distinct architecture decision. Whether nested scrolling is necessary for intended daily use remains **PENDING**.

## Recommendation and host check

**NO-GO for production integration now.** The main-world monkey-patching concern is addressed only by a compiled candidate, not a demonstrated isolated WebView2 runtime. End-to-end outstanding-callback bounds and active shutdown are unresolved. Public-site tests are therefore deferred. This is a focused blocker, not a framework or architecture migration decision.

One reproducible owner-side synthetic check is documented in the probe README. Expected output is the `isolated_probe page_global_absent=true dom_shared=true page_patch_calls=0` record, followed by positive movement records. A timeout/error or missing record is a failure/inconclusive result; do not proceed to public pages. This host procedure uses only a new disposable root and bundled fixture.

The owner-approved active-operation overlay is assessed separately in [F6.2A Visual Overlay Feasibility](F6_2A_VISUAL_OVERLAY_FEASIBILITY.md). It is not implemented, and its runtime geometry/z-order checks remain pending. The overlay does not alter this production NO-GO.

## References

- [Microsoft WebView2 `ICoreWebView2` API](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2) — asynchronous `CallDevToolsProtocolMethod` API; `ExecuteScript` runs in the top-level page document.
- [Chrome DevTools Protocol Page domain](https://chromedevtools.github.io/devtools-protocol/tot/Page/) — includes `createIsolatedWorld` and `getFrameTree`.
- [Chrome DevTools Protocol Runtime domain](https://chromedevtools.github.io/devtools-protocol/tot/Runtime/) — includes context-specific `evaluate`.
