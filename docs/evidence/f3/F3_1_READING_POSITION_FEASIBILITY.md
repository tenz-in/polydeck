# F3.1 — Persistent Reading Position Feasibility and Architecture

**Review state:** F3.1 investigation complete; **F3.2 is not authorized**.  
**Baseline:** `6d7975c401348fe47d93edb4781ba40b1740af8b` (F2.3 refinement).  
**Product principle:** continuity means returning to previously unseen older content without repeatedly scrolling through yesterday's already-read posts. Semantic restoration to the same post or reading boundary is a core requirement. New posts inserted above that boundary must not invalidate it. Pixel position is secondary and does not satisfy that requirement on a changing feed. Returning to latest content is an explicit action and must not automatically override continuous reading.

## Decision summary

The pinned Rust/Tauri/WebView2 stack can preserve a live view's scroll state while that same document and WebView remain alive, and browser session history has a standards-defined best-effort restoration behavior for history traversal. Neither gives Polydeck+ a documented host API to serialize a semantic reading boundary and restore it after the current application lifecycle destroys the view.

The only native, non-injection mechanism identified that could expose generic scroll position is Windows UI Automation's `ScrollPattern`. It reports normalized scroll percentages for a scrollable accessibility element, not a post identity. Microsoft documents the pattern and Edge's accessibility tree, but does not promise that a WebView2-hosted page exposes a stable, appropriate scroll container for every site. Polydeck+ has not run this against its child WebViews. It is therefore a **prototype candidate**, not a verified capability.

Semantic post anchoring in Bluesky and Reddit would require obtaining a stable identifier for the item at the reading boundary and later locating that item. Current app-visible WebView APIs do not provide such a semantic anchor. Reading page elements, accessible names or feed structure to infer one would cross the approved no-scraping/content-inspection boundary. Script injection, DOM access, platform APIs and feed extraction remain prohibited. A URL fragment can sometimes identify content when the website itself supplies it, but there is no generic way for the host to know which feed item is the reading boundary without inspecting page content.

**Recommendation:** do not begin a product F3.2 implementation under the current boundaries. The requested core outcome is not demonstrated feasible through the approved generic URL-based WebView architecture. A tightly bounded, disposable UI Automation prototype may test whether a pixel-percentage fallback works on controlled static content and whether WebView2 exposes usable scroll containers. Even if it passes, it is explicitly a static-site fallback and cannot be accepted as semantic feed continuity. Semantic support would require a separately reviewed and explicitly authorized change to the content-access boundary, or a generic browser-provided semantic-anchor API that is not present in the pinned stack. No such change is requested or made here.

### Later owner-authorized research exception

After this F3.1 review, the owner authorized a separate, narrowly scoped investigation of host-controlled isolated-world DOM inspection for one semantic item anchor. That authorization is not a production boundary change and does not authorize F3.2. The experiment, failed runtime attempt, security analysis and current conditional recommendation are documented in [F3.1B](F3_1B_SEMANTIC_ANCHOR_FEASIBILITY.md). This later decision supplements the F3.1 historical finding; it does not convert its unverified UI Automation fallback or semantic criterion into a pass.

## Scope and evidence method

This package is an API/source and architecture review. It adds no runtime dependency, application code, browser-profile data, or website integration. The exact project pins were read from `Cargo.toml` and `Cargo.lock`: Tauri `2.13.0` (with `unstable` for child WebViews), Wry `0.58.2` transitively, `webview2-com` `0.39.1`, and `windows-sys` `0.61.2`.

The prior F2.3 disposable runtime launcher started a process but did not expose a targetable Polydeck window or a native-ready marker; that known limitation is not retried in this bounded research package. Thus no controlled scroll restoration experiment is claimed. Source inspection confirmed that workspace switching creates target views, then closes the old views; this implementation does not retain inactive workspace documents in memory (`src/main.rs`, `switch_workspace_views`).

### Evidence labels

- **Documented:** an API/specification capability supported by the linked upstream documentation.
- **Source verified:** present or absent in the pinned local API/source or Polydeck source inspected for this package.
- **Experimentally verified:** exercised in a controlled runtime; none of the new scroll behavior was.
- **Assumption / pending:** plausible but not established on Polydeck's actual WebView2 child views.
- **Requires separate architecture approval:** conflicts with current explicit restrictions or would expand the security/content boundary.

## Pinned API and browser-state review

| Question | Finding | Status |
|---|---|---|
| Does Tauri `Webview` expose host scroll position/state or history-session serialization? | The pinned Tauri 2.13.0 API lists navigation, reload, `eval`, `eval_with_callback`, bounds, focus, cookies and WebView lifecycle methods; it has no native scroll-position or serialize/restore-session method. Child WebView creation is gated by Tauri's `unstable` feature. | **Source verified**; [Tauri 2.13.0 Webview API](https://docs.rs/tauri/2.13.0/tauri/webview/struct.Webview.html) |
| Does Wry expose a native scroll-position API? | Wry 0.58.2 exposes URL/history navigation, evaluation, bounds, focus and lifecycle methods, but no scroll-state API. `evaluate_script` and callback evaluation exist; using them to read/modify third-party page state would be script access and is prohibited for this scope. | **Source verified**; [Wry 0.58.2 WebView API](https://docs.rs/wry/0.58.2/wry/struct.WebView.html) |
| Does WebView2 persist page scroll in its profile/UDF? | Microsoft documents the user data folder for browser data such as cookies, permissions and cached resources, and profiles within the UDF. The reviewed API overview does not document persistence of WebView/tab session history or a host operation to save/restore page scroll. Treat profile persistence as authentication/browser-data persistence only. | **Documented boundary; scroll persistence unsupported by reviewed API**; [WebView2 APIs and user data](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/overview-features-apis?tabs=win32cpp) |
| Does browser history restore scroll on Back/Forward? | The HTML standard defines scroll restoration data for session-history traversal; a browser attempts restoration for restorable scroll regions, potentially repeating while content loads, subject to the document not having been scrolled by the user and other behavior. `history.scrollRestoration` controls auto/manual behavior. This is browser behavior for history traversal, not an application persistence API across destroyed WebViews or process restart. | **Documented web-platform behavior; host scenario unverified**; [HTML Standard: restoring persisted state](https://html.spec.whatwg.org/multipage/browsing-the-web.html), [History.scrollRestoration](https://developer.mozilla.org/en-US/docs/Web/API/History/scrollRestoration) |
| Can UI Automation expose scroll metrics without page scripts? | Windows UIA `ScrollPattern` provides vertical/horizontal percentage and view size, plus scrolling operations; the pattern has no associated events. Microsoft Edge exposes an accessibility/UIA projection of web content. That does not establish which WebView2 accessibility element implements scroll for a given site, whether nested containers can be distinguished safely, or whether metrics remain stable across page changes. | **Documented primitives; Polydeck support INCONCLUSIVE**; [UIA Scroll control pattern](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-implementingscroll), [Edge accessibility/UIA](https://learn.microsoft.com/en-us/microsoft-edge/accessibility/) |
| Can browser session history identify a post? | No reviewed Tauri/Wry/WebView2 host API returns a semantic item identity for the current visual reading boundary. The platform history specification stores scroll positions for navigable regions, not a social post identity exposed to the host. | **Source/spec review; no host semantic-anchor API identified** |

The WebView2 API overview includes an API area for navigation history, but that means controlling back/forward and receiving navigation information. It is not equivalent to a serializable browser tab/session snapshot or semantic reading marker.

## Strategy comparison

Scores are qualitative for the requested goal: 1 = poor, 5 = strong. “Security fit” scores adherence to the existing no-injection/no-scraping boundary.

| Strategy | Accuracy for same post | Cross-site compatibility | Dynamic-feed fit | Security fit | Privacy | Runtime/perf | Maintenance | Android portability | Complexity | Assessment |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| A. Native browser/session-history restore | 1 | 2 | 1 | 5 | 5 | 5 | 4 | 3 | 1 | Useful opportunistically for Back/Forward in a live WebView. No reliable application restart/workspace semantic restore. |
| B. Geometric scroll percentage (UIA) | 1 | 2 | 1 | 5 | 4 | 3 | 2 | 1 | 3 | Potential no-injection fallback for a single exposed scroll container. Percent is relative to current content extent, so inserted/deleted posts shift the reading boundary; nested and virtualized scrollers remain uncertain. |
| C. Semantic anchor from DOM/script/accessibility content | 5 | 2–4 | 5 | 1 under current rules | 1–2 | 2 | 1 | 1–2 | 5 | Technically the likely way to identify a post, but obtaining/locating item identity from third-party content is DOM/content inspection or scraping for this product. Prohibited and not approved. Site-specific templates also age quickly. |
| D. Hybrid semantic anchor plus UIA/pixel fallback | 4 | 2–4 | 3 | 1 under current rules | 1–2 | 2 | 1 | 1–2 | 5 | Reduces some failure cases only if the semantic part exists; inherits the same authorization blocker and may still fail on virtualized feeds. |

Ratings reflect architecture evidence and reasoned assessment, not benchmark results. Android portability is a future consideration only; no Android work or abstraction is authorized.

## Content-class and lifecycle matrix

The table distinguishes the requested **same-content boundary** from an approximate viewport location. Status terms follow the owner request.

| Content class | Same live document | Reload same URL | Workspace switch (current close/recreate) | App restart | New content inserted above | Deleted/reordered item | Status / reason |
|---|---|---|---|---|---|---|---|
| Controlled long static page | A still-live document owns its current viewport; this is not a persistent app record | Browser behavior varies; a percentage could approximate | Native view is closed and recreated; no persisted offset today | No documented WebView2 host session restore | Usually no insert; percentage could still drift if layout changes | Not applicable | Browser lifecycle distinction **documented in principle**; Polydeck scroll behavior and geometric restoration **PENDING experiment** |
| Nested-scroll fixture | Current DOM keeps each scroll container while view lives | Browser may restore some regions on history traversal | Host has no native per-container snapshot | No host restore API | Container sizes/content can change | Container can be replaced | **INCONCLUSIVE**; UIA pattern selection and nested state need a controlled prototype |
| Bluesky main timeline | Position exists while current WebView remains alive | Site may use dynamic client routing/rendering | Current workspace switch recreates column views | Profile persistence does not imply page position persistence | Old posts shift in viewport when new posts are prepended | Virtualization/reordering may remove a rendered item | Semantic boundary **UNSUPPORTED within current approved APIs/boundaries**; live/reload details **PENDING owner/runtime validation** |
| Bluesky list/custom feed | Same as main timeline | Feed route may change; no verified app integration | View recreated | No documented host state restore | Same dynamic-feed risk | Same virtualization risk | **UNSUPPORTED for semantic anchor; runtime specifics PENDING** |
| Reddit home/subreddit | Position exists while current page/view remains alive | SPA/site behavior may differ by route and account state | View recreated | No documented host state restore | Ranking/new posts can shift earlier content | Content can be inserted/removed/re-ranked | **UNSUPPORTED for semantic anchor; runtime specifics PENDING** |
| Generic static website | Same live viewport persists | Native history may opportunistically restore | View recreated by workspace transition | No documented application session restore | Possible layout shift | Usually static, but not guaranteed | Pixel fallback **candidate only; PENDING** |
| Generic dynamic/infinite/virtualized website | Live state while document survives, subject to site behavior | Re-render may reset/adjust position | View recreated | No host restore API | Content insertion shifts geometry | Items may not exist in DOM/accessibility tree | Semantic anchor **unsupported within current boundary**; geometric percent low confidence |

“Verified in principle” in the first row refers only to the trivial lifecycle fact that a still-open WebView retains its currently rendered view. It is not an F3 acceptance result.

### Navigation and persistence lifecycle

| Transition | Browser/platform behavior | Polydeck host capability and result |
|---|---|---|
| Scroll within the current document | Renderer updates its live scrollable regions | No Tauri/Wry native getter or setter. UIA percentage is a possible, untested Windows observation. |
| Same-document fragment or SPA/history route | The current document and session-history entry may remain active; site code can manage scroll behavior | No app-level semantic item identity. Any route-specific behavior is site-controlled and unverified. |
| Cross-document navigation then Back/Forward | HTML session history has a documented best-effort scroll restoration model for traversal | May restore within a live browser history context. This does not give Polydeck a durable reading marker, and host behavior on these WebViews is untested. |
| Reload current page | Site/browser may preserve or reset scroll depending on implementation and timing | No pinned host API to snapshot/restore exact or semantic position; not acceptance evidence. |
| Switch workspace | Current `switch_workspace_views` creates target WebViews and closes old column views | The previous document is destroyed; no scroll state is captured. Authentication data remains a separate WebView profile concern. |
| Exit and restart app | WebView2 UDF/profile retains documented browser data such as cookies/cache | No documented app-managed WebView session-history or scroll restoration; position persistence is not established by profile persistence. |

This distinction is important: normal browser history traversal may opportunistically restore geometric positions even when Polydeck does nothing. That is not a cross-restart or same-post guarantee.

## Controlled experiment plan and current result

No experiment was run because the available disposable launcher previously produced no targetable Polydeck window. Retrying without a new diagnostic basis would not create trustworthy evidence. No owner profile or personal site was inspected.

If an isolated prototype is later approved, use only local, deterministic pages and a disposable config/profile root:

| Fixture | Deterministic change | Measurement |
|---|---|---|
| Long static page | fixed headings/paragraphs and known document height | UIA scroll pattern availability, reported percent/view size, restore error in viewport heights |
| Nested scroll | independent outer and inner scroll regions | discoverable scroll elements and whether each can be selected without examining text |
| Delayed layout | reserve/expand image-like blocks after load | position drift before/after late layout |
| Insert-above | prepend fixed-height cards after saved point | whether saved percent remains at the same card (expected no) |
| Delete/reorder | remove or reorder cards | behavior when geometric and logical positions diverge |
| Infinite/virtualized | small fixture that recycles card nodes | scroll metric stability and absence of persistent item identity |

At each case capture: current view state; capture timing (workspace switch, navigation, close); re-open/reload behavior; bounds and resize changes; keyboard/mouse focus; whether restoration occurs before any user input; and any view/UIA failures. Store only fixture-generated IDs and numeric metrics. Do not put site content into logs. A successful fixture result would establish only that fixture behavior, not compatibility with Bluesky/Reddit.

## Persistence, privacy and lifecycle recommendation

If a limited geometric feature is separately approved for static sites, keep its state in the existing versioned workspace JSON rather than creating a database:

- Store at most one bounded record per configured column, keyed by stable `workspace_id` and `column_id`, with a finite normalized vertical percentage, capture timestamp, and a schema version.
- Associate it only with the column's existing configured navigation identity and profile assignment. Do not duplicate full URLs in a reading-position record; clear the record whenever URL or profile changes, when a different top-level navigation is committed, when a column/workspace is removed, or when the user resets the position.
- Never persist page text, post titles, accessible names, element paths, cookies, tokens, credentials, or browser storage. A hash of URL/query data is not needed and should not be treated as anonymization.
- Persist only after debounce on explicit lifecycle boundaries (column navigation away, workspace switch, normal application shutdown) if the data can be read safely. Use existing atomic JSON replacement and bounded validation/recovery. No high-frequency polling until resource cost is measured.
- Duplicate workspace/column behavior must create independent position metadata or start at the top; never share mutable reading state across cloned columns. Deleting a workspace removes only its metadata, never browser profiles.
- On restore, make one best-effort attempt after the target WebView's native readiness. Cancel if the user has already interacted. Offer a per-column “Resume reading” preference and an explicit “Go to latest/top” command; automatic return to newest content must never override an established reading boundary.

This model is only a proposal for approximate scroll percentages and must not be described as semantic reading-position persistence. Because UIA has no scroll event on the documented ScrollPattern, timely capture would likely require polling or host lifecycle checkpoints; polling overhead and accuracy are unmeasured.

## UX recommendation

The primary UX outcome is “continue with older posts not yet encountered without repeatedly crossing yesterday's already-read posts,” not “return to the same number of pixels from the top.” The new clarification is incorporated as a core requirement:

1. A future implementation must identify the same content boundary after new items arrive above it.
2. New posts must not cause Polydeck+ to push the user back into already-read items or jump automatically to the latest content.
3. Returning to latest/top remains an explicit action.
4. Pixel restoration may be offered only as a clearly labelled static-site fallback and never as fulfillment of the dynamic-feed criterion.
5. Reading marker, new-item count, and latest-content navigation can be considered without permanent chrome, but their design follows only after a feasible compliant anchor strategy is approved.

No shell, UI, or persistence changes are made in F3.1.

## Security and boundary assessment

| Proposed access | Current decision |
|---|---|
| Use WebView2/Tauri native navigation and lifecycle metadata already available to the host | Within current boundary; insufficient by itself for post identity |
| Read only UIA `ScrollPattern` numeric scroll percentage/view size | Potentially within a narrow native accessibility boundary; requires separate isolated spike and security review; not yet verified |
| Read UIA item name/description/text to find a post | External content extraction; treat as scraping for this product; not authorized |
| Inspect DOM, inject scripts/CSS, use CDP to query page, patch history APIs, or scrape feed data | Prohibited by current project constraints |
| Call Bluesky/Reddit APIs or create platform-specific integrations | Prohibited |

External web content stays in native WebViews with the existing shell-only Tauri capabilities. Any future accessibility client must be a native host-side component; it must not expose a command or data bridge to remote WebViews. This document does not change the permission model or add an accessibility service.

## Recommended F3.2 decision and acceptance criteria

### Recommended decision

**F3.2 semantic implementation: NO-GO under the unchanged current boundary.** No host API in the pinned stack supplies a persistent semantic reading anchor, while generic semantic extraction from a social feed conflicts with the no-scraping rule. This is a bounded feasibility conclusion, not evidence of a Tauri/WebView architecture failure.

**Optional bounded research spike:** if separately approved, test UIA scroll percentages on local fixtures only. It may inform a static-web fallback but cannot close the primary reading-continuity requirement. Do not add dependencies to the application until this test proves both usefulness and acceptable lifecycle/performance.

### Proposed next-package boundary

If the owner wants one bounded follow-up without changing the current external-content rules, the only recommended F3.2 scope is a disposable Windows UI Automation feasibility spike on local fixtures: determine whether one numeric vertical `ScrollPattern` can be found and sampled/restored on static and nested fixtures, record accuracy and overhead, and stop. It must not traverse/read accessible names, text, link destinations, roles beyond selecting the scroll provider, or site structure. Pass criteria would be limited to repeatable pixel-percentage restore on the tested fixtures, safe no-op when no unique scroll provider exists, bounded local-only numeric diagnostics, and no application dependency changes. A pass would authorize only review of a static-site fallback, **not** semantic feed continuity or the Issue #2 product objective. Under current constraints there is no product F3.2 scope that can satisfy the core semantic acceptance criteria, so the recommended disposition is to hold semantic implementation at the review gate rather than ship a misleading pixel-only feature.

### Future F3 acceptance (unchanged core requirement)

- **Semantic core:** on representative dynamic feed fixtures and approved Bluesky/Reddit owner tests, reopen at the same previously encountered post or immediately adjacent reading boundary after new items are inserted above it.
- Preserve the boundary across column reload, workspace switch, normal app restart, column reorder, duplication, URL/profile change, and workspace deletion with explicitly defined reset/clone semantics.
- Never automatically jump to newest content after the user resumes reading or begins interacting; provide an explicit latest/top action.
- No cross-column, workspace, or profile leakage; no page text, credentials, cookies, tokens, or content in configuration/logs.
- Bounded, debounced, crash-safe local writes and measurable resource impact; malformed state safely recovers.
- If a site/page cannot provide a compliant anchor, state that clearly and offer a deliberate fallback. A scroll percentage does not pass the semantic dynamic-feed criterion.
- Accessibility, focus, reload timing, late-loaded content, virtualization, changed layout, and deletion of the anchor are tested explicitly.

These criteria cannot currently be met using only the documented native capabilities identified here. The architecture review must decide whether to keep F3 blocked, seek a separately scoped exception, or explicitly reprioritize a non-semantic static-site-only feature. A static-only feature is not equivalent to the requested Issue #2 outcome.

## Risks and unresolved questions

1. UIA scroll containers in Wry/Tauri child WebViews may be absent, ambiguous, or different for each web application; no runtime observation exists.
2. UIA `ScrollPattern` reports normalized geometric position and has no associated events. Stable low-overhead capture timing is unknown.
3. Dynamic feeds can prepend, delete, rerank, and virtualize items. Percent or pixel offsets cannot preserve an item identity through these operations.
4. Browser history restoration is controlled by user agent and page behavior and only applies to a session-history traversal; it is not durable application state.
5. A robust semantic solution likely requires page-level item identity. Under current product rules, gathering it generically from third-party content is not allowed.
6. Adding Windows UIA client bindings may introduce a new direct dependency or require an expanded `windows-sys` feature set. No dependency change is approved or made.
7. Android reuse is unresolved and intentionally out of scope. UIA is Windows-specific; no platform-independent abstraction should be introduced absent an approved cross-platform plan.

## Reference links

- [Tauri 2.13.0 `Webview`](https://docs.rs/tauri/2.13.0/tauri/webview/struct.Webview.html)
- [Wry 0.58.2 `WebView`](https://docs.rs/wry/0.58.2/wry/struct.WebView.html)
- [Microsoft WebView2 API overview, navigation history, user data, accessibility](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/overview-features-apis?tabs=win32cpp)
- [HTML Standard: session-history scroll restoration](https://html.spec.whatwg.org/multipage/browsing-the-web.html)
- [MDN: `History.scrollRestoration`](https://developer.mozilla.org/en-US/docs/Web/API/History/scrollRestoration)
- [Microsoft UI Automation Scroll control pattern](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-implementingscroll)
- [Microsoft Edge accessibility and UI Automation](https://learn.microsoft.com/en-us/microsoft-edge/accessibility/)

