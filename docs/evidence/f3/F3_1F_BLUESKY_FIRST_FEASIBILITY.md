# F3.1F — Bluesky-First Feasibility and Origin Diagnosis

**Baseline:** `e168778`
**Status:** **INCONCLUSIVE** — origin mismatch not diagnosed; the new host-side diagnostic run stopped before WebView window creation. No Bluesky DOM was inspected.
**Scope:** Bluesky only. Reddit semantic reading-position work is deferred pending a clearly permitted approach. F3.2 remains unauthorized.

## Outcome

F3.1E did not establish a Bluesky incompatibility: its probe never ran. Its third run did establish a disagreement between a Tauri finished-load callback classified as `https://bsky.app` and the CDP main-frame origin check. The earlier harness intentionally omitted the URL, so that evidence cannot distinguish a redirect, bootstrap timing, frame selection, stale callback, or a controller-attribution problem.

For F3.1F, the isolated harness was instrumented to compare sanitized Tauri navigation and page-load events, `ICoreWebView2.Source`, and the CDP main-frame URL. Diagnostics contain only stage, scheme, a coarse host class, the literal hostname `bsky.app` or `tauri.localhost` when applicable, and presence/consistency booleans. They never record paths, query strings, fragments, credentials, frame IDs, loader IDs, page content, or account information. The strict `https://bsky.app` gate is unchanged. See the [sanitized runtime markers](F3_1F_ORIGIN_DIAGNOSTICS.json).

The first launch of the instrumented comparison build created a fresh disposable profile and returned without emitting a diagnostics file. A second, materially improved launch added startup markers: it recorded Tauri setup entry but emitted no “window built” marker, navigation event, page-load event, native `Source`, or CDP frame observation. The process was absent after the command returned. This narrows the second run to a host startup/termination boundary before WebView navigation, but does **not** identify why it stopped. The Windows Application event log query was unavailable in this execution environment, so no crash record could be correlated. Since the runs did not reach the comparison points, the F3.1E origin mismatch remains unresolved. No fallback origin or route was allowed and no DOM or anchor script ran. Disposable profiles were not removed because process-family/creation-time cleanup evidence was not available.

### Pinned Tauri/Wry source trace

Source review against the cached pinned crates narrows the earlier hypotheses. In Wry `0.58.2`, its WebView2 “Started” callback is attached to `ContentLoading`, its “Finished” callback to `NavigationCompleted`, and both obtain the callback URL through `ICoreWebView2.Source`. Tauri Runtime Wry `2.13.0` forwards that Wry URL into Tauri's `PageLoadPayload`. Therefore the callback is a snapshot of the current WebView2 source when Wry handles the event; it is not the original requested URL or an independent bootstrap URL. This makes a bootstrap-only explanation less likely, but it does not rule out a redirect or a navigation occurring between callback and the later asynchronous CDP frame-tree response. `Page.getFrameTree.frameTree.frame` denotes the root/main frame. The probe obtains the CDP controller through the same Tauri window event's `with_webview` callback, but runtime evidence is still needed to confirm the callback and retrieved controller agree during a live navigation. No specific redirect, stale frame, or controller mismatch was proven.

Pinned implementation references: [Wry 0.58.2 WebView2 backend](https://docs.rs/crate/wry/0.58.2/source/src/webview2/mod.rs), [Tauri Runtime Wry 2.13.0 callback forwarding](https://docs.rs/crate/tauri-runtime-wry/2.13.0/source/src/lib.rs), [Tauri 2.13.0 `PageLoadPayload`](https://docs.rs/crate/tauri/2.13.0/source/src/webview/mod.rs).

## Official Bluesky frontend source review

Reviewed the public [`bluesky-social/social-app`](https://github.com/bluesky-social/social-app) repository at upstream commit [`8e52eba582581756eab73c538db5b53deeda4f77`](https://github.com/bluesky-social/social-app/tree/8e52eba582581756eab73c538db5b53deeda4f77), listed on the repository's `main` history as the 2026-09-07 snapshot. This is an implementation review, not a stable website DOM/API contract.

| Area | Source finding | Feasibility implication |
|---|---|---|
| Feed identity | Feed manipulation code keeps post AT URIs and derives internal React keys from post URI plus repost context. | A stable identity exists in the app's internal data model; source review did not establish that a supported permalink or stable identifier is exposed as a rendered semantic DOM attribute. |
| Timeline construction | `PostFeed.tsx` maps feed slices to rows and may add thread/context/interstitial rows, placeholders, and pagination behavior. | A visible post permalink is a plausible one-item browser-level candidate, but row structure and selector assumptions are implementation details. |
| Virtualization | `List.web.tsx` uses an app-specific virtual list and maintains row-node/index mappings as rows mount. | Off-screen posts may not exist in the DOM. Restoration beyond currently rendered rows would require bounded interaction with virtualized loading and is not established by source review alone. |
| Incremental loading | Feed query code uses cursor-paged results; the UI fetches later pages as the list reaches its end. | Page order, cursor continuation, and layout timing can change during navigation. No automatic loading is authorized in this feasibility stage. |
| Following updates and order | `FeedPage.tsx` handles a “Load Latest” path and refresh behavior; feed tuning/deduplication can alter displayed slices. The examined source does not give an external DOM consumer a durable chronological-order guarantee. | New posts may be presented separately or the list may be reshaped. A reading boundary must be tested in the actual Following context rather than inferred from static source. |
| Existing read position | The reviewed code contains list scrolling and a Load Latest action, but no documented, externally supported semantic read-boundary persistence contract was found. | The product feature would remain a local Polydeck behavior, coupled to a versioned Bluesky DOM adapter. |

Pinned source links: [`feed-manip.ts`](https://github.com/bluesky-social/social-app/blob/8e52eba582581756eab73c538db5b53deeda4f77/src/lib/api/feed-manip.ts), [`PostFeed.tsx`](https://github.com/bluesky-social/social-app/blob/8e52eba582581756eab73c538db5b53deeda4f77/src/view/com/posts/PostFeed.tsx), [`FeedPage.tsx`](https://github.com/bluesky-social/social-app/blob/8e52eba582581756eab73c538db5b53deeda4f77/src/view/com/feeds/FeedPage.tsx), [`List.web.tsx`](https://github.com/bluesky-social/social-app/blob/8e52eba582581756eab73c538db5b53deeda4f77/src/view/com/util/List.web.tsx), and [`post-feed.ts`](https://github.com/bluesky-social/social-app/blob/8e52eba582581756eab73c538db5b53deeda4f77/src/state/queries/post-feed.ts).

The internal post URI and React key are not treated as public interface guarantees. No private runtime state, undocumented service endpoint, or authentication data was used or reviewed.

## Provider compatibility and privacy

The [Bluesky Terms of Service](https://bsky.social/about/support/tos) apply to the app, website, and services; the current page identifies an update dated 2025-08-14. Its third-party-services section says users are responsible for reviewing applicable third-party terms. The reviewed text did not state a clear rule specifically allowing or prohibiting a local reading-position feature that inspects one visible rendered post link. That silence is not blanket permission. This report is not legal advice.

The intended operation is materially narrower than collecting a feed: a user-visible page, one currently visible reading boundary, a minimal local identifier and viewport ratio, no history, no post text, no transmission, and no background harvesting. Nonetheless, automated DOM inspection and durable page-derived identifiers leave policy uncertainty. Before an authenticated Following-feed test or product integration, ask Bluesky Support (`support@bsky.app`) whether this specific local, user-directed, one-item reading-position behavior is permitted. Do not treat source-code availability or the AT Protocol as permission to inspect hosted page state.

## Validation ledger

| Check | Status | Evidence |
|---|---|---|
| Privacy-safe origin diagnostic implementation | **PASS — code/build** | Isolated spike only; strict origin validation retained; diagnostic schema excludes paths, query, fragments, credentials, page data, and full unexpected hostnames. |
| Pinned spike build and formatting | **PASS** | `cargo check --offline` and `cargo build --offline --release` for `spikes/f3_1d/wv2-host`; Tauri 2.13.0 / Wry 0.58.2 / `webview2-com` 0.39.1, separate spike target. |
| Reproduce Tauri callback vs native Source vs CDP frame comparison | **PENDING / blocked before observation** | One diagnostic run entered setup, but no WebView window build or navigation events were observed. Latest sanitized markers are in `F3_1F_ORIGIN_DIAGNOSTICS.json`. |
| Root cause of F3.1E origin mismatch | **INCONCLUSIVE** | No new native Source or CDP frame values were obtained; do not relabel the earlier mismatch as a redirect or architecture failure. |
| Public profile isolated-world creation and one-anchor read | **PENDING — not reached** | Strict host-origin check remained in place. No DOM was accessed and no anchor was captured. |
| Same-document/reload restoration on public Bluesky page | **PENDING — not reached** | No public-page experiment occurred. |
| Following-feed semantic continuity with new posts | **PENDING — requires separate owner-side test** | No authenticated profile was used. No harness for interactive sign-in was created because the public-page prerequisite failed. |
| Provider permission for DOM-derived reading anchor | **PENDING clarification** | Terms do not clearly address this specific feature; request a scoped clarification from Bluesky Support before authenticated testing/product use. |
| Reddit reading-position work | **DEFERRED** | No Reddit site was opened. Revisit only if a clearly permitted, reviewed approach is identified. |
| Production code/dependencies/capabilities modified | **PASS — unchanged** | All changes confined to isolated F3.1 spike and feasibility docs; no production integration. |

## Bounded next action and decision

The requested public-page prerequisite did not pass, so no interactive Following harness is supplied in this package. A single host-side reproduction command for the sanitized diagnostic build is:

```powershell
cargo run --offline --release --manifest-path .\spikes\f3_1d\wv2-host\Cargo.toml --target-dir .\target\f3_1f_wv2 -- --site=bluesky
```

Expected evidence, if runtime initialization completes, is `target\f3_1e\origin-diagnostics.json` with only coarse origins and lifecycle stages. Stop if any origin is not `https` + `bsky.app`; do not weaken the gate. The run used here stopped before the WebView window-built marker. Do not repeat this exact procedure without a changed diagnostic basis.

**Recommendation: C — DEFER F3.** This is not a finding that Bluesky is technically incompatible. It reflects two unresolved prerequisites: the diagnostic host did not reach a WebView/navigation event to resolve the origin disagreement, and provider permission for automated DOM-derived anchors is materially uncertain. Keep the semantic requirement and F3.2 authorization pending. Do not start another open-ended research cycle. If the owner later chooses to pursue this feature, the smallest next gate is provider clarification plus one separately reviewed owner-side Following-feed test using a dedicated disposable profile and explicit capture/reload/restore controls. No credentials may be requested or inspected.
