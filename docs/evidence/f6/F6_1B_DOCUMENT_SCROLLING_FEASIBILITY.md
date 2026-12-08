# F6.1B — Bounded Document Scrolling Feasibility

**Baseline:** `b4e1e80`  
**Result:** **CONDITIONAL GO for a separate security review and owner decision only**  
**Production external-page execution:** not authorized  
**F6.2:** remains unauthorized

## Decision summary

The isolated Windows experiment demonstrates that a host can issue short, fixed `window.scrollBy()` calls to one of four native Tauri/Wry/WebView2 child views. Static pages move by the requested CSS-pixel distances, a synthetic feed can append items during the bounded sequence, and native cancellation, navigation, and closing the target view stop further calls. The test did not use real websites, production profiles, or production code.

This is enough to justify reviewing a narrowly scoped security exception for explicit user-requested scrolling. It is not approval to execute script in external pages. No production integration, dependency change, site adapter, or website access is included. Nested scroll containers are not supported by the root-document-only approach. Memory/CPU profiling and cancellation during application shutdown remain pending.

## Prototype and execution boundary

The harness is under [`spikes/f6_1_feed_rewind`](../../../spikes/f6_1_feed_rewind/README.md). It uses four bundled synthetic documents and an explicit disposable profile root. Each view has a separate WebView2 data directory. External navigation is rejected; the executable exposes no application command, remote IPC capability, debugger port, or connection to Polydeck profiles.

The prototype uses pinned Tauri `2.13.0` with its `unstable` feature for child WebViews, Wry as provided by that Tauri version, and the existing isolated spike pins `webview2-com 0.39.1` and `windows 0.62.2`. No production dependency graph or lockfile changed. The operation calls Tauri `Webview::eval_with_callback` with a generated expression that contains only the fixed `window.scrollBy(0, N)` operation and returns `window.scrollY`. `N` is a Rust-generated integer, bounded to 1–4,096 CSS pixels. The result is accepted only as a finite JSON number within a fixed range. There is no arbitrary script-text input or general-purpose evaluation command.

The Rust owner selects one view, fixes the intensity (5, 15, 30, or 60 viewport heights), limits calls to 60, applies a 180 ms pause between calls, and enforces a 35-second operation deadline plus a one-second result-callback timeout. Only one operation may be active. Explicit native-menu cancellation sets a Rust atomic flag checked at each call boundary. A per-view host navigation generation increments on top-level navigation start; same-URL reload is included. The same generation checks run before and after each asynchronous callback. Navigation and target-view closure cancel an operation. No listener is installed in the page to detect user input.

WebView2/Tauri script evaluation is asynchronous. The worker waits for its bounded callback result; it does not block the UI message pump. This matters because WebView2 requires its UI thread/message pump to continue processing. The tested call executes in the page's ordinary JavaScript world, not a privileged isolated world. The fixed operation contains no host bridge, but it is still script execution in a document and therefore requires its own production security review. A hostile page can interfere with the semantics of page APIs; the host validates results but cannot make the page trustworthy.

## Runtime evidence

Actual Windows runtime checks used four simultaneously visible native child WebViews and only local fixtures. The fixture layout and synthetic content are shown in [the privacy-safe runtime screenshot](F6_1B_SYNTHETIC_RUNTIME.png); numerical records are in the [sanitized runtime trace](F6_1B_RUNTIME_TRACE.txt). Raw runs remain under ignored `target/f6_1_feed_rewind/run-*` directories and are not part of the repository.

| Scenario | Result | Evidence |
|---|---|---|
| Four independent native views start | PASS | Run 03 reported four navigation starts and ready state. The screenshot shows four separate fixture surfaces. |
| Soft static scroll | PASS | 5 × 426 CSS px = 2,130 requested and moved; per-call callback total 7.13 ms; full operation 733 ms including four 180 ms pauses. |
| Medium dynamic-feed scroll | PASS | 15 × 426 = 6,390 CSS px moved in 2.564 s; callback total 36.04 ms. |
| Dynamic loading | PASS | During a bounded Extreme attempt, the synthetic feed moved from 6,390 to 9,372 CSS px. After returning to its top, the fixture reported 48 items (28 initial plus one 20-item batch), demonstrating append-on-scroll without content extraction by the host. |
| Strong level | PARTIAL | The 30-viewport level was invoked on the nested-container fixture. Root `window.scrollY` stayed at zero and the operation ended after one call. Strong-distance movement on a root-scrolling document was not separately measured. |
| Extreme static and end-of-content | PASS | A 60-viewport request reached the static document end after 44 calls; the last partial movement was 316 CSS px. Total movement was 18,634 CSS px from an initial `scrollY` of 4,260; operation time 7.840 s. |
| Explicit cancellation | PASS | Native Cancel stopped an Extreme operation after 7 calls. Stop latency measured 103 ms after cancel request. |
| Same-URL reload race | PASS for exercised case | A reload during an Extreme operation incremented column 2 generation from 1 to 2. Nine calls completed before `navigation_started`; the worker then finished cancelled, with no later calls. Cancellation latency was 95 ms. This is observed race coverage, not a formal proof for every scheduler ordering. |
| Target-view destruction | PASS for exercised case | Closing the target WebView cancelled the operation after 7 calls; worker stop latency was 131 ms. The target view was then closed. |
| Nested scroll container | UNSUPPORTED by design | The fixture disables outer document scrolling; root `window.scrollY` remained zero. Scrolling the nested pane would require element selection/geometry inspection or input routing, outside this authorization. |
| Normal idle shutdown | PASS — limited | The window closed normally in disposable runs and the named prototype process was absent afterward. CIM process-family attribution was unavailable in this execution environment. |
| Shutdown during active operation | PENDING | Two attempted runs closed normally but the operation did not start, as confirmed by the absence of a `start` record. No success is claimed. |
| Focus preservation | PENDING | The prototype does not explicitly request focus, but a formal before/after focus assertion was not captured. |
| CPU, private memory, rendering responsiveness | PENDING | No attributed process-family sampler was available. Callback and end-to-end timing above are not substitutes for CPU or memory measurements. |
| Android | NOT TESTED | Architecture-level only; equivalent WebView script execution and lifecycle semantics require platform verification. |

The trace records only synthetic column numbers, operation levels, numeric scroll positions/distances, timings, call counts, outcome and host navigation generations. It contains no page URLs, text, account data, or browsing content.

## Findings and limitations

1. **Root-document scroll is feasible in the pinned Windows stack.** CSS-pixel movement matched requests until the document reached its end. A dynamic fixture was able to append an ordinary synthetic batch while the host continued individual bounded calls.
2. **No persistent page script is necessary.** Each call is a one-shot host expression; spacing and cancellation remain Rust-owned. Page event listeners are not added by the harness.
3. **Cancellation is cooperative at call boundaries.** The 95–131 ms observed stop latencies cover native cancellation, reload, and view close. An already dispatched browser call cannot be recalled. User wheel, pointer, or keyboard activity inside a website is not observed and therefore does not automatically cancel; adding page listeners or broader native input observation would require separate review.
4. **Nested scrolling is an explicit limitation.** The function targets the root document only. Supporting arbitrary nested scrollers would require document/element access or another input route and is not part of this proposal.
5. **Responsive render/load behavior is only lightly measured.** The synthetic pages stayed interactive enough for controls and native menu operations, but no frame-time, CPU, memory, sleep/wake, or extended stability profile was collected.
6. **Document-generation checks reduce stale work but do not prove every race impossible.** The same-URL reload test showed the expected cancellation sequence. Production review must verify callback/navigation ordering and prevent a queued call from being applied to a subsequent document under all relevant timing cases.

## Security exception proposal

The existing cosmetic CSS-only exception does not authorize this behavior. A separate, narrow exception would be required before any external-page execution. Proposed scope for review:

- One user-initiated operation on exactly one currently owned website WebView.
- Fixed host-owned root-document scroll function only; bounded numeric distance and call count.
- No caller-provided script, selector, URL, page data, content extraction, persistent script, page-to-host bridge, site-specific automation, or reading-history storage.
- Rust owns target identity, deadlines, cancellation, and monotonic navigation generation. No calls after observed navigation or target removal.
- Validate only numeric geometry results; discard them after the operation.
- External websites receive no new privileged Tauri commands or capabilities. The review must explicitly address running the fixed call in the page's main JavaScript world and hostile page monkey-patching.
- Immediate user cancellation is explicit/native. Automatic cancellation on arbitrary page interaction is not promised without separately reviewed input observation.

Required before production use: security-owner approval of this exception, a focused review of main-world execution and same-URL navigation ordering, and an owner decision on nested scroll containers and cancellation semantics. No production execution is approved by this feasibility report.

## Recommendation

**CONDITIONAL GO for a separate security review and product decision; NO-GO for F6.2 implementation today.** The synthetic technical premise is demonstrated for root-document scrolling in the Windows Tauri/Wry/WebView2 stack. Production remains blocked by the unapproved external-page execution exception, incomplete focus/active-shutdown/resource testing, and the documented nested-scroller limitation. F3 remains deferred. Modifier-wheel horizontal navigation remains separate and unimplemented.

## References

- [Tauri 2.13.0 `Webview::eval_with_callback`](https://docs.rs/tauri/2.13.0/tauri/webview/struct.Webview.html#method.eval_with_callback) — asynchronous result serialized as JSON; child `WebviewBuilder` is gated by Tauri's `unstable` feature.
- [Microsoft WebView2: Call web-side code from native-side code](https://learn.microsoft.com/en-us/microsoft-edge/webview2/howto/js) — `ExecuteScript` runs in the current page and returns JSON-encoded results.
- [Microsoft WebView2 threading model](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/threading-model) — the UI-thread message pump services WebView2 callbacks; blocking it can deadlock asynchronous script completion.
