# F6.1 — Feed Rewind Feasibility

**Baseline:** `06717d1`\
**Outcome:** **NO-GO for F6.2 production integration on the current Tauri/Wry windowed-WebView path.** The isolated native prototype starts, renders four synthetic views, and opens the native selection/intensity menus. Its first targeted scroll attempt proves that the pinned windowed controller does not expose the WebView2 input interface required by the documented direct-input API. No scroll event was delivered. No production changes were made.

## F5 functional closeout

The owner confirms that manual filter-list updates succeeded and that Reddit showed no visible advertisements during the latest browsing test. Record this as **F5 functional acceptance for the observed use only**. It is not a universal filtering guarantee or full F5 technical acceptance.

The following remain unverified and are mandatory F7 release gates: automatic update runtime; review-launcher runtime; CSS grammar/parser validation; same-URL navigation-generation behavior; broader compatibility and false-positive recovery; app-level callback, startup, memory, CPU and multi-view performance; process lifecycle; fresh dependency advisory audit; and other existing security/release requirements. None is marked passed by the owner’s functional acceptance. See [F5.3 final acceptance](../f5/F5_3_FINAL_ADBLOCK_ACCEPTANCE.md) and the [acceptance ledger](../f4/ACCEPTANCE_LEDGER.md).

## Scope and constraints

F6 Feed Rewind is an explicit, user-triggered downward scroll within one selected website column. It does not find a previous post, preserve a semantic boundary, retain reading history, or replace deferred F3. Provisional levels are Soft ≈5, Medium ≈15, Strong ≈30, Extreme ≈60 viewport heights. Owner calibration is not complete.

The spike is a separate Windows Tauri executable using only four bundled local synthetic pages and four profile directories below a mandatory disposable root. There are no remote origins, application commands, Tauri capabilities, social sites, authenticated profiles, production imports, user-data defaults, page-to-host bridges, or production dependency changes. Numeric operation and fixture status logs contain no page text or browsing URLs.

## Native scrolling feasibility comparison

| Route | Evidence | Assessment |
|---|---|---|
| WebView2 `ICoreWebView2CompositionController.SendMouseInput` | Microsoft documents this API for sending mouse input to a WebView. The installed Tauri child WebViews are created through Wry's ordinary windowed controller. At runtime, COM `QueryInterface`/`cast` from the exposed `ICoreWebView2Controller` to `ICoreWebView2CompositionController` failed on the first input attempt. | Documented input API, but incompatible with the controller Tauri/Wry supplied. No input was sent. Composition hosting would require a different WebView creation/composition path and a new architecture review. |
| Tauri `Webview::with_webview` | Pinned Tauri `2.13.0` exposes a main-thread `PlatformWebview` callback. The child-WebView APIs used for the spike require Tauri's `unstable` feature. Tauri warns that underlying platform crates may change in minor releases when using this callback, so the dependency must remain pinned and isolated behind the existing compatibility boundary. | Useful for accessing the controller and establishing the runtime boundary. It supplies the ordinary controller, not a documented targeted scroll method. |
| Wry windowed WebView | Pinned Wry `0.58.2` creates a windowed WebView2 controller. Wry documents a Windows WebView HWND extension, but it is not exposed by the Tauri `PlatformWebview` wrapper used here. | A Windows-message experiment against a public host HWND could be reviewed separately. It is not proved here, is not a WebView2 scroll contract, and cannot be substituted for this failed test. Private Chromium HWND traversal is excluded. |
| Windows `SendInput` / global mouse automation | Windows input injection targets the active desktop input stream rather than an explicitly selected WebView controller. It can affect unrelated controls or steal focus. | Rejected: not column-scoped and outside the approved constraints. No global hook or input automation was used. |
| DOM/JavaScript scrolling | A WebView evaluation could call scrolling APIs in a page, but would execute against external website content and would require a separate security exception. | Not authorized. The existing CSS-only cosmetic-filtering exception does not authorize arbitrary JavaScript scrolling. No such code was used. |
| Accessibility scrolling | UI Automation may expose scroll patterns for some rendered documents, but WebView2 does not provide a guaranteed cross-site, pixel/distance-accurate contract for document and nested scrolling. | Not used; availability, consistency and independent column targeting were not established. |

The pinned interface/source references and tested code path are recorded in the spike. Official references: [WebView2 CompositionController](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2compositioncontroller?view=webview2-1.0.3650.58), [Tauri `Webview::with_webview`](https://docs.rs/tauri/2.13.0/tauri/webview/struct.Webview.html), [Tauri `PlatformWebview`](https://docs.rs/tauri/2.13.0/tauri/webview/struct.PlatformWebview.html), and [Wry Windows WebView extension](https://docs.rs/wry/0.58.2/wry/struct.WebView.html).

## Prototype and reproducibility

Source: [`spikes/f6_1_feed_rewind`](../../../spikes/f6_1_feed_rewind/README.md). The isolated manifest pins Tauri `=2.13.0` (feature `unstable`), `webview2-com =0.39.1`, `windows =0.62.2` (`Win32_Foundation`), and build dependency `tauri-build =2.8.0`; its lockfile resolves Wry `0.58.2`. It has a separate lockfile; the production dependency graph is unchanged.

Runtime environment: Windows 11 Home 25H2 (`10.0.26200.10075`), `rustc 1.99.1`, Cargo `1.99.1`. Installed WebView2 runtime directories included `158.0.4370.45` and `158.0.4370.61`; the active runtime process could not be attributed, so the exact runtime used is **PENDING**.

Build from the repository root:

```powershell
cargo build --offline --release --manifest-path spikes/f6_1_feed_rewind/Cargo.toml --target-dir target/f6_1_feed_rewind
```

Run with a fresh disposable root:

```powershell
target/f6_1_feed_rewind/release/polydeck-f6-1-feed-rewind-probe.exe --user-data-root target/f6_1_feed_rewind/run-review
```

The debug build was launched on Windows 11 and rendered four separate local WebViews: long static content, incrementally appended synthetic items, a nested scroll container, and an independent static page. Four synthetic document-title readiness events were recorded by the first 250 ms sampler. The native Target column and Feed Rewind menus rendered and accepted selection.

After choosing a target and Soft, the exact runtime trace was:

```text
ready window=f6-1-rewind views=4
fixture_title_events=4 elapsed_ms=250
target_selected=1
start op=1 target=1 level=soft provisional_viewports=5 inputs=71
dispatch_failure op=1 error=windowed Wry controller does not expose ICoreWebView2CompositionController
finish op=1 target=1 sent=0 elapsed_ms=0 cancelled=true
```

The sanitized copy is [`F6_1_RUNTIME_TRACE.jsonl`](F6_1_RUNTIME_TRACE.jsonl). The visible UI and menu were captured during this runtime session; no persistent screenshot file was created. The target app window closed after Alt+F4 and disappeared from the UI bridge's open-window list. A Windows CIM process-family query was denied by the host. One `msedgewebview2.exe` process was visible but could not be safely attributed; it was not terminated. Therefore owned WebView2 process cleanup remains **PENDING**, and the disposable profile root was left intact.

## Provisional distance calculation

The prototype estimates a wheel notch as 54 CSS pixels and uses a 760 CSS-pixel fixture viewport. It calculates 71, 212, 423 and 845 inputs for Soft through Extreme, respectively, bounded at 900 inputs. These are estimates only: no wheel input was accepted, so actual distance, scroll speed, dynamic-load cadence, cancellation latency and end-of-content behavior were not measured. The values do not establish pixel-accurate intensity. Owner calibration remains required before any product integration.

The runtime input path is one native wheel packet per `SendMouseInput`, at the center of the selected view, in batches of 12 with a 160 ms pause, a 35-second operation deadline and a 900-input maximum. The attempt failed before the first packet; these are implementation bounds, not measured scrolling behavior. The native Cancel Rewind menu and application exit set the cancellation flag, but active-scroll cancellation and cancellation upon unrelated user input were not runtime-tested. The spike worker is detached rather than joined at shutdown; because no input operation remained active during the close test, bounded worker completion under cancellation is also unverified. This prototype lifecycle must not be reused as a production worker design.

| Behavior question | Finding |
|---|---|
| Exact target column | The prototype retains a selected native child WebView and attempts input only through that child controller. Menu selection passed; actual targeted scrolling is blocked at controller-interface negotiation. |
| Distance and smoothness | A 54 CSS-pixel/notch estimate makes the four requests approximately 5/15/30/60 viewport heights. Real WebView2/Windows wheel settings vary; accuracy and perceived smoothness were not measured. |
| Dynamic/infinite content | Fixture 2 appends items in bounded 20-item chunks near the bottom, with a fixture cap of 200. Since input count was zero, append-on-scroll and pauses were not exercised. |
| Nested containers | Fixture 3 places a nested scroll region inside the page. Wheel input normally acts at the pointed location; this route did not reach it, and no verified mechanism here can force the root document versus a nested target. |
| Background or partly visible columns | The native menu can choose a child independent of its scroll position. Whether dispatch to a background/partly clipped view avoids focus changes has not been established. `SendInput` was rejected because it targets desktop input rather than a selected controller. |
| Horizontal workspace movement | This isolated fixed 2×2 prototype has no production horizontal workspace. It has no demonstrated modifier-wheel routing mechanism; the existing modifier-wheel enhancement remains separate and pending. |
| Cancellation | Source checks a cancellation flag between bounded inputs/batches. Cancel menu and process exit set it. Change-target/user-input cancellation and cancellation latency were not demonstrated. |
| Android | No direct Android counterpart to WebView2 `ICoreWebView2CompositionController` exists in this probe. Android WebView owns different native input/event APIs; background column targeting and matching bounded wheel semantics would require a separate platform test. No Android compatibility claim is made. |

## Acceptance matrix

| Check | Status | Evidence / limitation |
|---|---|---|
| Release spike compiles | **PASS** | `cargo build --offline --release` completed. Artifact: `target/f6_1_feed_rewind/release/polydeck-f6-1-feed-rewind-probe.exe` (ignored build output). |
| Intensity-bound unit tests | **PASS** | 2/2 tests cover provisional calculations and 900-input cap. They do not test WebView scrolling. |
| Windows native app starts with an explicit disposable root | **PASS** | Debug app opened; no product/default profile used. A prior direct release launch exited before showing a window; cause is inconclusive. |
| Four synthetic independent WebViews render | **PASS** | Four fixture readiness title changes; visible runtime window showed four local fixture panes. |
| Native target and intensity menus | **PASS** | Target selection and Feed Rewind menu were opened and selected using the native menu. |
| CompositionController input path | **FAIL** | Runtime QI from ordinary Wry `ICoreWebView2Controller` failed. Sent wheel input count = 0. This is a specific unsupported interface boundary, not a scroll-distance test. |
| Static/dynamic/nested page scrolling, all intensity levels, independent column behavior | **PENDING / BLOCKED** | No scroll input was delivered. No scrolling correctness result is claimed. |
| Dynamic loading, nested-scroll targeting, end-of-content | **PENDING / BLOCKED** | The fixture documents these behaviors, but the interaction route failed before exercising them. |
| Immediate/user-input cancellation and overlapping operation rejection | **PENDING** | Cancellation state is bounded in source; an active scroll could not be created to verify cancellation. No click/key listener was introduced into website content. |
| Navigation/workspace/close cancellation | **PARTIAL** | Application-exit flag is implemented; production workspace lifecycle does not exist in this isolated probe. No active input operation could be observed canceling. |
| Scroll latency, responsiveness, CPU/memory delta | **PENDING** | No scroll occurred; no performance comparison was meaningful. Four views started, but no process-family resource sample was captured. |
| Main process normal window close | **PASS — limited** | Alt+F4 closed the visible probe window and it disappeared from the UI bridge window list. |
| WebView2 process-family cleanup / attribution | **PENDING** | CIM access denied; one un-attributed WebView2 process remained visible and was not touched. |
| Security boundary | **PASS — source/runtime scope** | Local bundled routes only; no external navigation, commands, capabilities, page-to-host bridge, remote content, or personal profiles. Fixture JS is local synthetic content and is not evidence authorizing production website injection. |
| Android compatibility | **PENDING** | No Android dependencies or implementation. Android WebView input delivery is not assumed equivalent. |
| Horizontal Alt/Ctrl+wheel route | **NOT TESTED / PENDING** | No relevant route was demonstrated. Existing backlog deferral remains unchanged. |

## Results and resource observations

The only measured interaction timing is the immediate controller-interface failure (`elapsed_ms=0`, `sent=0`). Four readiness title changes arrived by the 250 ms sample; this is not a complete startup benchmark. Scroll behavior, CPU, memory, batch timing, dynamic loading, focus preservation and cancellation responsiveness have no valid measurements. The failed release launch and denied process attribution are retained as environment/runtime limitations rather than treated as passes.

## Recommendation

**NO-GO for F6.2 production integration using the current Tauri/Wry windowed controller.** The native operation required by the proposed path cannot be performed on the controller supplied by the pinned host, and every behavioral acceptance criterion depends on delivering that input. Do not switch to arbitrary external-page JavaScript or global input automation.

If the owner later wants to reopen F6, the narrow next architecture question is whether a supported host-owned native message path can target the public Wry host HWND reliably, or whether WebView2 composition hosting can be introduced without destabilizing column ownership and geometry. Either requires a separately approved, isolated single-view feasibility test and fresh security/lifecycle review. This report does not authorize that work, production integration, F6.2, or F3. F3 remains deferred.

Modifier-wheel horizontal navigation remains a separate backlog item; it was not implemented or tested here.
