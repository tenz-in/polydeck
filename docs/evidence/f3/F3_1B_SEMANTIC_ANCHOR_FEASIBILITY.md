# F3.1B — Restricted Semantic Reading Anchor Feasibility

**Review state:** F3.1B investigation package prepared; production integration and F3.2 are not authorized.  
**Baseline:** `ee518bbe36cd6872efc4e5fc09ec6cd19bc40f84`  
**Decision:** **CONDITIONAL GO for a single isolated WebView2 fixture experiment only; F3.2 is NO-GO at this gate.** No Bluesky/Reddit live-site testing or production bridge is approved by this recommendation.

## Decision context

The owner has clarified that continuous reading means resuming at the same previously encountered post or reading boundary after new items appear above it. Pixel restoration is secondary; automatically jumping to the newest content is unacceptable. The F3.1 finding that the pinned native APIs provide no semantic reading-anchor API remains correct.

For this package, the owner separately authorizes a narrow experiment: host-controlled, read-only inspection of a minimum amount of rendered DOM needed to identify one visible item's stable identifier/permalink and relative viewport position, followed by bounded programmatic scrolling to restore that item. The exception is limited to disposable local fixtures and, after a separate review of fixture results, explicitly authorized test pages. It does not amend production security policy, authorize social-site access now, or authorize F3.2 implementation.

## Evidence labels

- **PASS** — directly verified by source review or command result stated here.
- **PENDING** — the check did not run or has not been verified.
- **INCONCLUSIVE** — an attempt occurred but did not produce evidence about the criterion.
- No result in this report is an owner-account/live-feed acceptance result.

## API and isolation findings

The pinned Tauri 2.13.0 `Webview` and Wry 0.58.2 `WebView` expose evaluation and navigation methods but no native scroll-state or semantic-anchor API. Ordinary Tauri/Wry script evaluation executes in the page's JavaScript context and is not an isolated-world mechanism. [Tauri 2.13.0 Webview API](https://docs.rs/tauri/2.13.0/tauri/webview/struct.Webview.html) · [Wry 0.58.2 WebView API](https://docs.rs/wry/0.58.2/wry/struct.WebView.html)

WebView2 documents `ICoreWebView2.CallDevToolsProtocolMethod` for Chromium DevTools Protocol methods. CDP `Page.createIsolatedWorld` can create a separate JavaScript execution context for a frame, and `Runtime.evaluate` can target that context. This isolates the probe's JavaScript globals and prototypes from page JavaScript; it **does not** isolate the shared DOM. Page scripts can still mutate, remove, reorder, spoof, or hide nodes, and page layout can change between capture and restore. CDP is maintained by Chromium rather than the WebView2 team, so protocol support and lifecycle behavior are an additional maintenance surface, not a first-class Tauri contract. [WebView2 security guidance](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/security) · [WebView2 CDP integration](https://learn.microsoft.com/en-us/microsoft-edge/webview2/how-to/chromium-devtools-protocol) · [CDP Page domain](https://chromedevtools.github.io/devtools-protocol/tot/Page/) · [CDP Runtime domain](https://chromedevtools.github.io/devtools-protocol/tot/Runtime/)

The security guidance warns that all web content is untrusted and that host script execution must be origin-validated. A persistent document-created script is especially risky because it runs after future navigations. The experiment therefore uses a one-shot isolated world for a verified fixture document rather than a global script injection. Navigation/document-generation changes must invalidate an outstanding probe and its result.

## Candidate anchor model

The minimum useful record is a version, a stable item key (preferably the canonical permalink), a normalized position within the viewport, and a bounded container hint. It must not contain post text, title, author, media, feed contents, credentials, cookies, tokens, or browser storage. A permalink is local reading-history data and must be treated as sensitive.

Capture should identify the item intersecting a defined reading line (for example 30% from the top of the content viewport), validate that it has exactly one usable same-site item permalink, and save its top-edge fraction within the relevant scroll viewport. Prefer a bounded hit-test at the reading line followed by a short ancestor walk over enumerating every feed item. This minimizes work and avoids collecting a list of feed identifiers. Reject missing, ambiguous, oversized, malformed, or cross-origin identifiers.

Restore should locate only the exact saved identifier within a bounded, currently rendered region; align the same item approximately to its saved viewport fraction; and verify the result once after layout settles. New items above the anchor then do not change the identity being restored. If the item is deleted, reordered outside the loaded region, ambiguous, or not yet rendered, report a non-sensitive status and leave the view where it is. Do not automatically jump to the latest item.

Virtualized and incremental feeds may not keep the saved item in the DOM. A later design may allow a small, explicitly bounded number of user-site-specific older-content requests, but only after adapter and interaction behavior are reviewed. It must stop on user input, a deadline, a navigation change, an ambiguity, or its attempt cap. It must not harvest feed pages, continue in the background, or load an unbounded history. A permalink alone is insufficient if following it leaves the feed context or cannot restore the feed boundary.

## Platform feasibility (documentation only)

### Bluesky

Bluesky's public post record model uses repository AT URIs of the form `at://{DID}/app.bsky.feed.post/{rkey}`; the official app code also uses a post URI as an internal identity. This is evidence that stable post identifiers exist in the platform model, not evidence that the current timeline/list/custom-feed DOM exposes them in a stable or host-safe way. Canonical web routes may be derived from a profile and record key, but that route does not itself restore a feed position. [Bluesky post records](https://github.com/bluesky-social/bsky-docs/blob/main/docs/advanced-guides/posts.md) · [Bluesky app feed code](https://github.com/bluesky-social/social-app/blob/main/src/lib/api/feed-manip.ts)

**Status: PENDING.** No live Bluesky page, personal profile, or authenticated session was opened or inspected. DOM selectors, virtualization, inserted items, custom-feed/list behavior, and navigation restoration are unverified.

### Reddit

Reddit supports user-visible post/comment share links, so stable per-item permalinks exist as a product concept. The support documentation does not guarantee the shape or stability of the rendered DOM, a machine-readable identifier, or persistence in a personalized feed. [Reddit sharing help](https://support.reddithelp.com/hc/en-us/articles/53602138490388-How-do-I-share-Reddit-content-off-Reddit)

**Status: PENDING.** No live Reddit page, personal profile, or authenticated session was opened or inspected. Home-feed and subreddit layouts, virtualization, responsive changes, and feed-context restoration are unverified.

Neither platform's public documentation establishes a supported semantic reading-anchor API for an embedded browser host. Site adapters would be brittle and require maintenance whenever the sites change markup or rendering behavior. Generic semantic conventions could work for some ordinary sites but cannot be assumed for either primary platform. A hybrid approach is the only plausible direction: generic item/permalink heuristics first, then a very small reviewed adapter only where essential and explicitly permitted. This is a feasibility recommendation, not approval to build adapters.

## Experiment artifacts and execution result

An unintegrated local fixture harness is present under `spikes/f3_1b/`:

- `fixtures/feed.html` contains synthetic items and local operations for insertion above, reorder, deletion, virtualization, incremental loading, delayed layout, and nested scrolling. It makes no remote requests and contains no real account data.
- `anchor_probe.js` is an experimental capture/restore probe that reads only synthetic article/permalink structure and numeric geometry.
- `runner.mjs` starts a separate Edge process with a disposable profile and loopback DevTools endpoint, then attempts an isolated-world CDP run. It does not connect to Polydeck or a personal profile.

`node --check` passed for the runner and probe. The runtime harness was attempted twice. On each attempt the Edge root process exited with code 0 before writing `DevToolsActivePort`, so no isolated context was created and no fixture scenario executed. Edge reported as installed was version `158.0.4370.61`. A process-tree query for the specific experiment path was denied by the execution environment; two generated profile directories remain under ignored `target/f3_1b/`. They are disposable test data only, but cleanup and child-process-family state were not verified. No further launch retry was made.

| Check | Result | Evidence |
|---|---|---|
| Probe/runner JavaScript syntax | **PASS** | Both `node --check` commands exit 0. |
| CDP isolated-world separation at runtime | **PENDING** | Edge exited before its DevTools port appeared. |
| Local capture/restore scenario matrix | **PENDING** | No fixture scenario executed. |
| Insert-above and reordering semantic preservation | **PENDING** | Requires the fixture matrix to execute. |
| Delete, virtualization, incremental-load fallback | **PENDING** | Requires the fixture matrix to execute. |
| Delayed layout and nested scrolling | **PENDING** | Requires the fixture matrix to execute. |
| Bluesky custom feeds/lists/main feed | **PENDING** | No live-site or authenticated-profile test. |
| Reddit home feed/subreddits | **PENDING** | No live-site or authenticated-profile test. |
| Polydeck integration, cross-column isolation, persistence, cancellation | **NOT IMPLEMENTED / PENDING** | No production code or dependency changed. |
| Disposable browser process/profile cleanup | **INCONCLUSIVE** | Root process exit observed; family query denied; generated profiles retained. |

## Security and privacy assessment

An isolated JavaScript world is a useful separation for probe code but is not a privacy boundary for the DOM. The host remains responsible for verifying the exact current origin, top-level/frame identity, and document generation before and after each evaluation. It must discard late results after navigation, workspace change, column close, cancellation, or user interaction. Treat CDP output and every DOM-derived string as untrusted; accept only a strict bounded record with an expected origin and scheme, maximum identifier length, finite normalized geometry, and no unexpected fields. No script, capability, Tauri command, or message listener should be exposed to a remote page.

The production path, if separately authorized, should make the native host initiate the narrowly scoped inspection and receive the result directly. It should not expose an IPC command that remote content can invoke. Use one operation at a time, strict deadlines, bounded DOM traversal, no repeated polling, no persistent page hooks, and immediate cancellation on user scroll/key/pointer input. Do not log identifiers or URLs. Persist at most one anchor per column/navigation identity locally; clear it on URL or profile change, column/workspace deletion, and explicit reset. Duplicated workspaces should start without a copied anchor unless a reviewed product rule says otherwise. No synchronization or export.

The main residual risks are hostile DOM spoofing, mutation races, CDP lifecycle/version changes, accidental over-collection, platform markup churn, and semantic loss in virtualized feeds. Origin and shape validation reduce accidental misuse but cannot make DOM content truthful. Any observed identifier must be used only to restore a local reading boundary, not as an instruction or privileged action.

## Performance and compatibility

At the F3.1B gate, the draft probe enumerated matching article/permalink elements and had not been executed. F3.1C revised the experiment source to use a bounded viewport hit-test/ancestor walk and capped exact-anchor search; it still has no runtime results. See [F3.1C runtime report](F3_1C_SEMANTIC_ANCHOR_RUNTIME_POC.md). Production work would need a measured evaluation deadline, a strict per-operation work cap, no background observer, and cancellation on user interaction. A platform-specific recovery operation that loads older feed content could be slower, fail on ranking changes, or alter the user's current browsing context; it needs separate product review.

Semantic key plus viewport fraction is more resilient to content insertion than pixels alone, but exact pixel placement is not guaranteed after responsive layout, font changes, media loading, or content edits. The saved key itself reveals a specific post the user read. The feature must remain local, minimal, inspectable/clearable, and absent from diagnostic logs.

The reading-anchor data model and high-level algorithm can be reused on Android, but the isolated execution mechanism cannot be assumed portable. Android `WebView.evaluateJavascript` runs in the page context; AndroidX WebKit message listeners are origin-scoped and feature-gated, and JavaScript execution-world support depends on the installed WebView/provider API. No Android implementation or dependency is authorized here. [Android WebView API](https://developer.android.com/reference/android/webkit/WebView#evaluateJavascript(java.lang.String,android.webkit.ValueCallback)) · [AndroidX WebViewCompat](https://developer.android.com/reference/androidx/webkit/WebViewCompat)

## Recommendation and next gate

**F3.1B: CONDITIONAL GO for a single isolated Windows WebView2 fixture experiment.** The reviewed APIs indicate a plausible host-controlled isolated execution context and the fixture/probe source is prepared. Runtime behavior remains unverified, and the current launcher did not reach CDP. The first next step is to make one bounded standalone Edge/WebView2 local-fixture run work and produce the full synthetic matrix; do not add Polydeck integration or access live social pages to troubleshoot it.

If the ordinary Windows environment still cannot execute that experiment, report the exact blocker and provide one host-side command/instruction set. Do not repeat the same failing launch without a changed diagnostic basis.

Only after a passing local matrix and a separate security review should the owner be asked to authorize a strictly bounded disposable test on Bluesky and Reddit. No account profile should be inspected or reused without an explicit test instruction. Any production F3.2 proposal must return for a distinct approval covering the exact page-access exception, persistence schema, user controls, cancellation, adapter support, and failure behavior. Pixel-only restore remains a fallback for static sites and does not satisfy continuous reading in dynamic feeds.

**Full Technical GO and Product GO remain outstanding.** No production code, application dependency, capability, workspace format, or authenticated profile was changed in F3.1B.
