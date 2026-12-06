# Polydeck+ — D5 RSS/Atom Technical Design

**Status:** D5.1C parser-hardening and DNS-lifecycle package is at its review gate. The original [D5.1 snapshot](evidence/d5/D5_1_TECHNICAL_SPIKE.md), [D5.1B evidence](evidence/d5/D5_1B_SECURITY_HARDENING.md), and [D5.1C evidence](evidence/d5/D5_1C_BLOCKER_RESOLUTION.md) are retained. The D5.1C report recommends D5.2 GO for owner review only; no D5.2/D5.3 implementation or production integration is authorized.
**Prepared:** 2026-12-06
**Target:** Windows 11 desktop; existing Rust, Tauri, and WebView2 architecture.

## 1. Purpose and boundaries

D5 adds RSS 2.0 and Atom 1.0 as a native reading column type alongside the existing Bluesky, Reddit, and generic website columns. Feed fetching and parsing run locally in the application. There is no backend, account integration, scraping of article pages, or database requirement. Opening an article swaps to a separate unprivileged article WebView inside the same column geometry; Polydeck+ does not fetch the article body or reuse website authentication profiles.

D4 is conditionally accepted by the project owner for progression to D5 design. Bluesky/Reddit live product acceptance, shared-session persistence in live columns, and the remaining D4 checks stay pending in [the D4 evidence ledger](evidence/d4/TEST_EVIDENCE.md). This does not imply Product GO.

This is the approved D5 architecture baseline. The owner authorized evaluating exact candidate pins only inside an isolated D5.1 spike. Do not integrate dependencies into the production application, change the workspace schema, implement an RSS view, or start D5.2/D5.3 until the D5.1 review passes and is explicitly approved.

### D5 implementation packages

- **D5.1 — Dependency confirmation, network security and parser spike:** disposable non-UI crate, exact candidate metadata and audits, controlled network/parser tests, and reader isolation refinement. **D5.1B** addressed HTTP/DNS/parser blockers; **D5.1C** implements pre-feed structural limits and an owned resolver helper boundary. Results remain isolated to the spike. No production app/profile/config changes.
- **D5.2 — Column integration and reader UI:** only after D5.1 GO; add RSS/Atom as a first-class column and implement the approved compact reader surface.
- **D5.3 — Cache, refresh lifecycle and quality assurance:** bounded local JSON cache, refresh scheduling/lifecycle, recovery, and quality matrix.

## 2. Dependency review

Version snapshot checked on 2026-12-06. “Current stable” means the newest non-prerelease crates.io version visible in the sources below on that date. The D5.1C isolated crate compiles on local `rustc 1.99.1` / `cargo 1.99.1`. `quick-xml 0.42.0` is now an approved direct spike dependency (MIT, MSRV 1.86), already resolved through feed-rs; the 119-package graph is unchanged. D5.1C adds structural preflight and a bounded child-process resolver; see its evidence report for measured results and remaining package/provider checks.

| Candidate | Current stable | License | Dependency and toolchain observations | Assessment |
|---|---|---|---|---|
| `feed-rs` | 3.1.0 | MIT | Exact package manifest confirms Edition 2024 and no `rust-version` field. Normal dependencies include `jiff`, `mediatype`, `quick-xml 0.42.0`, `regex`, `serde`, `serde_json`, `siphasher`, `url`, and `uuid`; `ammonia` is optional behind `sanitize`. | Isolated build and parser suite pass on Rust 1.99.1. D5.1C preflights structure before this parser. Do not enable `sanitize`; HTML remains omitted. |
| `ureq` | 3.6.0 (2026-12-05) | MIT OR Apache-2.0 | Exact package manifest declares Rust 1.85, Edition 2024. Chosen features `default-features=false, features=["native-tls"]`; lock graph has 119 packages. Cookies, gzip, SOCKS, JSON and charset conversion are absent. Runtime config explicitly selects `RootCerts::PlatformVerifier`, `NativeTls`, and no proxy. | Controlled HTTPS fixtures prove the connector uses the resolved socket, keeps the origin hostname for certificate validation, and rejects wrong names/untrusted roots. Custom resolver/connector APIs remain unversioned. D5.1C bounds resolver teardown through an owned helper process; packaged-helper integration is pending. |

The isolated harness has four direct dependencies: `feed-rs = 3.1.0`, `quick-xml = 0.42.0`, `ureq = 3.6.0`, and `windows-sys = 0.61.2`. quick-xml is declared with default features disabled and only `encoding`; this unifies with the same feature already enabled through feed-rs and adds no package. windows-sys remains spike-only and enables `Win32_Foundation`, `Win32_Networking_WinSock`, `Win32_Security`, `Win32_System_IO`, `Win32_System_JobObjects`, `Win32_System_ProcessStatus`, and `Win32_System_Threading`. The production application's dependency graph remains unchanged.

The crate pages report `feed-rs` 3.1.0 with its current parser dependencies and MIT license, and `ureq` 3.6.0 with its feature-dependent HTTP/TLS dependency set. The `ureq` project documents explicit timeout controls, redirect limits, HTTPS-only mode, Windows/platform verification options, and that its resolver/transport extension APIs are not yet semver-stable. See [feed-rs crate documentation](https://docs.rs/crate/feed-rs/latest), [feed-rs 3.1.0 release notes](https://newreleases.io/project/cargo/feed-rs/release/3.1.0), [ureq crate documentation](https://docs.rs/crate/ureq/latest), and [ureq project repository and license](https://github.com/algesten/ureq).

`feed-rs` 3.1.0 is recent. Its release notes describe fixes for regressions and parser robustness; this is positive maintenance evidence, but also a reason to validate real feeds and pin the exact version after approval. RustSec published high-severity denial-of-service advisories for `quick-xml` before 0.41.0; feed-rs 3.1.0 currently resolves `quick-xml` 0.42.0. That resolves those specific version ranges, not all possible parser risks. See [RUSTSEC-2026-0194](https://rustsec.org/advisories/RUSTSEC-2026-0194.html) and [RUSTSEC-2026-0195](https://rustsec.org/advisories/RUSTSEC-2026-0195.html). No current crate-specific ureq advisory was found in this research pass; the approved lockfile must still pass a fresh `cargo audit`/equivalent review because transitive advisories can change.

The project is Apache-2.0. MIT and MIT OR Apache-2.0 dependencies are compatible with that project license; preserve required copyright/license notices in any future distribution. The transitive license set must be checked on the actual `Cargo.lock` and packaged artifacts before release.

### Dependency alternatives

- **Direct `quick-xml`:** Avoids the feed-rs wrapper and lets the application own the exact input model, but requires implementing and testing RSS/Atom element mapping, date variants, namespaces, content types, and malformed-feed recovery. It is not a smaller maintenance burden for this product and retains the need to harden XML handling.
- **`minreq` or another small HTTP client:** Could be measured as a lighter transport alternative, but it does not remove the need for timeout, redirect, trust-store, compressed-body, DNS/IP, and body-limit policy. No alternative is selected without the same feature and maintenance audit.
- **Windows WinHTTP through the already-used `windows-sys`:** Avoids a new general-purpose HTTP crate, offers Windows system proxy and certificate behavior, and is a valid fallback if ureq cannot enforce the destination-address policy. It adds platform-specific API, response streaming, redirect, and lifecycle code, so it is not the first choice for the current Windows-only PoC unless the security spike requires it.
- **`reqwest`:** Mature, but its async/Tokio-oriented stack and broader dependency surface conflict with the minimal-dependency goal for a small number of feed refreshes. Do not choose it absent evidence that bounded `ureq` or WinHTTP is inadequate.
- **Hand-written HTTP:** Rejected. It would increase protocol and security maintenance without a meaningful product benefit.

### Proposed dependency decision

Continue to evaluate feed-rs, quick-xml, ureq, and windows-sys only in the isolated spike. Use RSS/Atom only; reject JSON Feed. On Windows `NativeTls` uses Schannel; other platforms remain out of scope. Automatic compression, cookies, SOCKS, charset conversion, JSON, and multipart remain disabled. D5.1C passes its structural and deterministic resolver-lifecycle checks. The DNS helper must be packaged and launched successfully from the main application before production integration; if helper packaging or process ownership cannot be maintained, re-evaluate the approved WinHTTP fallback without relaxing destination restrictions. See [native-tls platform behavior](https://docs.rs/crate/native-tls/latest).

For HTML summaries, D5.1 recommends **not adding a converter in the first production RSS increment**: retain plain-text summaries, omit HTML summaries with a clear unavailable state, and preserve the original article link. `html2text 0.17.4` is a plausible separately approved option (MIT, MSRV 1.85, recent maintenance), but adds an HTML5 parser and a nontrivial transitive tree; resource behavior and exact audit still need review. Never place feed HTML in `innerHTML`, a WebView DOM, or the privileged shell. Do not enable feed-rs `sanitize`; sanitization is not a rendering boundary and adds `ammonia` without a current product need.

## 3. Architecture

### Column and geometry integration

Extend the existing serialized column model with a tagged content kind while keeping common fields (`id`, custom `title`, order, relative width, selected state) in the common record:

```text
Column {
  id: stable ID,
  title: custom title,
  width: relative width,
  content: Website { url, profile_id }
         | Feed { feed_url, refresh_interval, feed_cache_key }
}
```

Website profile assignments remain unchanged. RSS columns have no WebView2 browser profile or website authentication. Add a versioned configuration migration from the current website-only schema; old records become `Website` records without changing IDs, URLs, widths, order, workspace, or profile references. Reject invalid feed URLs and interval values during config recovery just as existing website fields are validated. Workspace creation, duplication, switching, and deletion continue to use the existing D3 model. Feed cache ownership is application-level and independent of workspace deletion.

Keep Rust authoritative for all native view geometry. Extend the existing `native_views.rs` compatibility seam to create, move, resize, hide/show, and destroy RSS reader/article child views with the same native column rectangle used by website columns. Do not add a second layout manager or another UI framework. The privileged shell is the `shell` WebView label, currently loaded at `https://tauri.localhost/index.html`; `capabilities/shell.json` scopes commands to that label. The bundled reader uses its own `rss-reader-{column_id}` label at the single exact local route `https://tauri.localhost/rss-reader.html`; it is not in the shell capability, and its navigation policy refuses `/index.html`, `/site-probe.html`, and all other local routes. An article opens in a second `rss-article-{column_id}` WebView, which allows validated external HTTP(S) destinations and blocks all `tauri.localhost`, file, popup, and permission paths. It has no shell capability or feed-data bridge. The local reader document uses the existing CSS design tokens but the website WebViews remain styling-independent.

Feed refresh requests originate in the privileged shell's explicit Refresh/Auto-refresh UI and are validated Rust commands. Rust fetches and parses the feed, then supplies a bounded, typed display DTO to the matching reader view. Do not expose a general-purpose fetch command to remote website views. Do not send WebView profile data, cookies, or website credentials with feed requests.

### Refresh and concurrency

- Manual refresh is always available on each RSS column.
- Use 30 minutes as the design-review default; allow intervals from 5 minutes to 24 hours plus Off. These values remain adjustable during product review.
- Only active-workspace feeds refresh automatically. Debounce app wake/workspace switching and avoid duplicate requests for the same feed URL.
- Bound refresh concurrency to two requests, queue other due feeds, and cancel queued work when a workspace closes. A running blocking network operation has a finite global timeout.
- Refresh in a worker, never on the UI/event-loop thread. Display `Refreshing`, `Updated`, or `Showing cached copy` state and preserve the last good entries on failure.

### D5 reader/article isolation refinement

Use two native surfaces in each RSS column slot: the bundled reader at the exact document URL `https://tauri.localhost/rss-reader.html` with a distinct `rss-reader-{column_id}` label and a separate unprivileged article WebView. The privileged shell route is `https://tauri.localhost/index.html` under label `shell`, whose command allowlist is scoped in `capabilities/shell.json`. Reader/article labels are never added to that capability. Reader navigation accepts only the exact scheme, host, path, and expected document generation; it refuses `/index.html`, `/site-probe.html`, query/fragment variants unless explicitly part of the route contract, and every other `tauri.localhost` route. Rust-to-reader DTO delivery is permitted only after native navigation state confirms the exact reader URL and generation token. Navigation start invalidates queued DTOs, and no DTO delivery or reader-specific script runs in the article surface.

Create the article WebView lazily on first open, with no shell capability, no feed DTO bridge, no local/file origin access, no popups or permissions, and a dedicated temporary profile distinct from all website profiles and from other article columns. Keep at most one article surface per RSS column in the active workspace (hard cap four); destroy inactive-workspace article surfaces. Back hides the article surface and restores the still-live local reader without reloading or navigating it remotely. Refresh updates Rust/cache state only and never replaces the article currently displayed. Both surfaces use the same Rust-owned column rectangle and only one is visible at a time. Remove a temporary profile only after its WebView has been destroyed, the WebView2 process family has exited, and file/profile locks are released; if cleanup cannot be verified, retain it for a later safe cleanup pass. Measure this extra WebView/profile memory and creation cost in D5.3. Prove route allowlists, generation gating, back/restore and cleanup before D5.2; otherwise D5.2 is blocked.

## 4. Data model and cache

The workspace JSON stores only feed configuration: stable column ID, feed URL, title, layout fields, and refresh interval. It stores no entry body, credentials, cookies, feed authentication secrets, or reading position. Authenticated/private feeds requiring user credentials are outside this initial D5 design unless a separate safe auth design is approved.

Use a small versioned per-feed JSON cache under `%LOCALAPPDATA%\PolydeckPlus\feeds\`. It is not a database. Use a stable cache key derived from normalized feed URL, safe atomic replacement, and app-level cleanup limits. Design-review defaults are at most 2 MiB per fetched response, 200 normalized entries per feed, summaries capped at 4 KiB of text, and 25 MiB aggregate cache with least-recently-used eviction. These are adjustable product defaults, not current implementation behavior.

Cache normalized display fields plus `ETag`, `Last-Modified`, `fetched_at`, and parser/cache schema version. Send conditional `If-None-Match`/`If-Modified-Since` headers; on `304`, retain the existing normalized entries. Never enable cookies. On fetch failure, retain cached entries and show stale age/error status. Feed bodies and cache entries are untrusted input; cap sizes before parse and before persistence. Workspace deletion does not delete caches; add an explicit cache cleanup action only if the owner wants one.

Entry identity for future reading-position work:

1. Use the feed's Atom `id` or RSS `guid`, namespaced by feed identity.
2. Otherwise use a validated canonical entry link, also namespaced by feed identity.
3. If both are missing, use a deterministic, bounded fallback key built from normalized feed identity, title, published/updated date, and source. Do not use Rust's randomized `DefaultHasher` as a persistent identifier.

This key is only stable entry identity. It does not implement GitHub Issue #2, read/unread state, scroll restoration, or any reading-position persistence.

## 5. UI/UX concepts for review

### Add Column panel extension

Extend the current local-shell selector with **RSS/Atom**. Selecting it changes fields to Feed URL, Column title, and refresh interval; profile selection is hidden because feed requests do not use browser profiles. Defaults are blank URL, title `RSS feed`, 30-minute refresh. Feed URL remains editable. The panel explains that Polydeck+ fetches feed metadata locally and opens article links at their original sites. The preset does not infer feeds by scraping pages.

```text
┌ Add a column ─────────────────────────────┐
│ Starting point  [RSS / Atom           ▾]  │
│ Feed URL       [https://…/feed.xml      ] │
│ Column title   [RSS feed               ] │
│ Auto-refresh   [Every 30 minutes       ▾] │
│ Feed data is fetched locally.             │
│ Article links open at their original site.│
│                       [Cancel] [Add]       │
└───────────────────────────────────────────┘
```

### Compact feed-column concept

Reuse the existing 32 px column header and 4 px divider / 18 px hit target. Feed columns show title, refresh state, Refresh, and compact overflow actions. The reader area is a native local view with title, source and date, safe summary text, and a link affordance. No article body, remote image, tracking pixel, or feed-provided HTML is loaded in the list view. Opening an entry activates a second unprivileged article WebView in the same Rust-owned column rectangle. The bundled reader stays alive but hidden; Back restores it without reloading. Refresh updates feed state only and never navigates or replaces the displayed article.

```text
┌ Polydeck+   Workspace ▾     +   Layout     ⚙ ┐
├ RSS: Tech news       ↻   ⋯ │ Bluesky …       ┤
│ Tech news             │ independent site    │
│ Source · 10:42         │                     │
│ Entry title            │                     │
│ Plain-text summary…    │                     │
│ [Open original article]│                     │
│ …                      │                     │
└────────────────────────┴─────────────────────┘
```

Use existing Light, Dark, and System semantic tokens; do not style or inject content into website columns. At narrow width, automatic narrow mode continues to show the selected column plus the existing all-columns picker. Keyboard access, focus indication, screen-reader names, refresh progress, stale cache, errors, and empty states are required. The wireframes are structural concepts only; detailed visual design and text labels require owner review before implementation.

## 6. Security model

RSS feeds are untrusted network input. The privileged shell only orchestrates validated commands and displays status. The RSS native view is a local static reader with no Tauri capabilities, no Node/IPC access, and no remote scripts. Website columns keep the existing navigation, popup, permission, and capability restrictions.

### Network requests

- **URL policy:** Initially require HTTPS, a hostname, no userinfo, no nonstandard port, and no privileged Polydeck shell origin. Supporting plain HTTP feeds is an unresolved product trade-off; do not silently downgrade an HTTPS feed.
- **Timeouts:** Propose 3 s DNS, 5 s connect/TLS, 5 s response-header, 10 s body, and 15 s total per refresh including redirects. The spike uses an explicit 15-second global HTTP deadline and a four-second owned DNS-helper deadline; controlled slow-header/body and helper-timeout cases pass. Main-app package shutdown and stalled-provider integration remain pending. A timeout never runs on the UI thread.
- **Response size:** Reject a declared `Content-Length` above the cap and enforce the same cap while streaming, since headers are untrusted. Disable gzip/Brotli until compressed and decompressed size limits can both be proven. Return a clear “feed too large” state.
- **Redirects:** Do not accept the HTTP client's automatic redirect policy as an SSRF control. Follow at most five redirects manually; relative path, query-only, network-path and absolute locations are resolved against the current URL and then revalidated at each hop. Controlled fixtures cover loops, downgrade, private targets and relative redirects.
- **Private-network access:** Block loopback, RFC1918, IPv4 link-local, shared/CGNAT, unspecified, multicast, broadcast, selected reserved and IANA special-purpose ranges; IPv6 loopback, link-local, unique-local, multicast, mapped private IPv4 and selected IANA special-purpose ranges; and mixed DNS answers containing any blocked address. Reapply for every redirect. This allow/deny table is pinned to the IANA registry snapshot updated 2025-10-09 and needs review when refreshed.
- **DNS rebinding:** A preflight DNS check followed by an independent client lookup is insufficient. The controlled HTTPS fixture proves the helper's Windows DNS result reaches the ureq TCP connector as the exact destination, while the original `feed.test` origin/TLS identity is preserved. Production resolver policy rejects all private and mixed public/private answer sets. The spike bounds concurrent work at two fetch workers and four queued items. Each resolver call owns one helper child in a kill-on-close Job Object; it is killed and waited at a four-second deadline. Tests cover repeated child timeouts, saturation, queued cancellation, pending resolver children, and pool shutdown. The actual Tauri package launch/helper adjacency and a genuinely stalled Windows DNS provider remain pending; see [D5.1C evidence](evidence/d5/D5_1C_BLOCKER_RESOLUTION.md).
- **TLS:** Windows native TLS uses Schannel and platform roots. The controlled fixture accepts its in-memory test root only for the test agent; a matching `feed.test` certificate succeeds, an incorrect hostname and platform-untrusted certificate fail. No trust root or system proxy setting was installed or changed. Test-host Windows proxy discovery is not enabled: the agent uses `.proxy(None)` and the `win-system-proxy` feature is absent; a child-process fixture with invalid upper/lowercase proxy environment values still connects directly.
- **XML/parser limits:** Accept RSS 2.0 and Atom XML only; reject JSON Feed for this phase. The 2 MiB cap and streaming quick-xml preflight run before feed-rs. Depth, element, attribute, namespace, entry, logical field, individual event, and aggregate decoded-text limits are enforced; DTD/custom entities and malformed/ambiguous input are rejected. Exact-limit, +1, hostile, Unicode, and namespace variants pass the D5.1C matrix, and an injected parser closure proves rejects do not reach feed-rs. The two RustSec quick-xml advisories are patched in 0.42.0; the local cargo-audit cache was stale and is called out. Resource probes are observations rather than hard execution/memory bounds. Raw HTML summaries remain omitted and unavailable; HTML-to-text conversion is a separate dependency/product review.
- **Rendering:** Use text-only DOM assignment (`textContent`) for title, source, date, and extracted summary. Never place raw feed content into `innerHTML`, never execute feed-provided markup/script, and never load feed images or enclosures in the reader. If HTML-to-text conversion is selected, it must be done by a separately reviewed maintained parser and tested with hostile markup. Entry URLs must pass the ordinary external HTTP(S) policy before opening.

## 7. Implementation sequence after approval

1. **D5 design gate:** The owner approved the architecture direction and provisional caps; product summary conversion remains subject to review. HTML summaries are omitted until a converter is reviewed.
2. **D5.1 — Dependency confirmation:** Original metadata and graph evidence is in [D5.1](evidence/d5/D5_1_TECHNICAL_SPIKE.md); follow-ups are in [D5.1B](evidence/d5/D5_1B_SECURITY_HARDENING.md) and [D5.1C](evidence/d5/D5_1C_BLOCKER_RESOLUTION.md). The 119-package graph remains isolated; direct quick-xml access is authorized only for the spike. Controlled HTTPS, TLS-name rejection, no-proxy behavior, structural XML limits, and helper-child shutdown tests pass.
3. **D5.1B/D5.1C security hardening:** The current D5.1C recommendation is GO for owner review only. The four-second owned-helper deadline and pre-feed structural preflight close the earlier blockers at spike level. Main-app helper packaging and a real stalled system DNS provider remain pending; no production capabilities or dependencies change.
4. **Parser spike:** quick-xml 0.42.0 runs a streaming structural preflight before feed-rs. Caps and hostile fixtures are recorded in D5.1C evidence. Parsing is synchronous; no caller-side timeout is represented as cancellation. Keep raw HTML out of all rendering paths and preserve the separate HTML-to-text dependency review.
5. **Column integration:** Add a tagged feed content kind and versioned workspace migration. Reuse Rust geometry, column identity, reorder, duplicate, width, focus mode, and native lifecycle behavior. Keep feed columns free of browser profile assignments.
6. **Reader surface:** Add a bundled static feed-reader document in a no-capability child WebView. Wire DTOs and user actions only through the privileged shell/native side. Add the Add Column RSS/Atom form, manual refresh, and automatic-refresh state.
7. **Cache and quality:** Add bounded atomic JSON cache, validators, stale fallback, LRU cleanup, and schema tests. Verify no credentials or article bodies are persisted.
8. **D5 review gate:** Provide test evidence, screenshots of Light/Dark/System concepts, security results, dependency audit, workspace integration, and limits. Do not start D6 until the owner accepts D5 behavior; do not infer Product GO.

## 8. Automated test plan

- Parser fixtures: RSS 2.0, Atom 1.0, namespaces, missing IDs, alternate published/updated fields, HTML/plain text summaries, Unicode, dates, empty feed, malformed XML, unsupported JSON Feed, and real-world fixture corpus with license/source provenance.
- Hostile parser fixtures: DTD/external entities, expansion attempts, deep nesting, huge attributes, excessive namespaces, oversized `xml:base`, invalid encoding, excessive entries, and truncated input. Assert bounded failures and patched XML dependency in the lockfile.
- URL/policy tests: credentials in URL, unsupported schemes, nondefault ports, shell/local origins, IPv4/IPv6 private/reserved ranges, mixed DNS answers, redirect loops, public-to-private redirect, relative locations, and downgrade from HTTPS.
- HTTP tests with controlled fake resolver/server: stalled DNS/connect/header/body, TLS hostname mismatch, expired/untrusted cert, response cap with and without Content-Length, redirect cap, `304` conditional response, and unchanged TLS SNI/host checks when pinning a public address.
- State/cache tests: feed column JSON round-trip, legacy website workspace migration, invalid feed URL/interval recovery, stable entry keys, atomic cache replacement, stale fallback, LRU/aggregate cap, duplicate feed cache sharing, workspace delete preserving cache, no credentials in workspace/cache models.
- UI/native runtime tests: add/remove/duplicate/reorder/feed-refresh, unequal width and focus restore, article open/back, independent adjacent website column state, narrow-mode selection, local feed child has no capability, and normal shutdown/process cleanup.
- Resource tests: one/two/four feed columns with controlled feeds at limit and under refresh, record process-family private working set and CPU. Feed refresh/parser time must not block layout or shell input. These do not substitute for the pending D6 Edge comparison or D4 live-site product checks.

## 9. Proposed acceptance criteria

### D5 technical acceptance

- RSS 2.0 and Atom 1.0 parse under audited exact dependency pins on the approved Windows toolchain; dependency license and vulnerability checks pass.
- All listed network, parser, rendering, capability, workspace-migration, cache, refresh, and lifecycle automated checks pass. No remote website can invoke feed commands or gain access to feed cache files.
- Response size, parser input, entry count, summary text, cache bytes, redirects, timeouts, and concurrency are bounded and verified.
- HTTPS certificates and hostname validation are enforced; private/local destinations and DNS rebinding are blocked at the actual connection boundary. If this cannot be proven, D5 is NO-GO pending a validated WinHTTP fallback.
- DNS shutdown completes within a documented bound, with no detached or accumulating resolver operations. The D5.1C spike implements a four-second owned-helper deadline and proposes a 20-second maximum refresh-pool shutdown; packaged application integration must verify these bounds before final D5 acceptance.
- The parser rejects all over-budget structure before feed-rs constructs a complete model; CPU/memory observations cover adversarial fixtures. D5.1C verifies the isolated preflight with approved quick-xml 0.42.0; production integration and the D5 final quality matrix remain pending.
- Multiple RSS columns coexist with Bluesky/Reddit/generic columns using Rust-authoritative geometry; reorder, duplicate, unequal widths, focus/restore, workspace persistence and narrow mode continue to work.
- Feed HTML/scripts/images are never loaded or executed in the reader; entries render as safe text and open validated original URLs in an unprivileged native WebView.
- Manual and automatic refresh work; cache revalidation and stale fallback are clear; normal close and startup restore remain reliable.

### D5 product review

- Owner can add a user-supplied RSS/Atom URL and customize title/refresh cadence.
- Entry rows expose title, publication date when present, source, readable summary, and an original-article action.
- Light, Dark, and System themes are consistent with the existing shell tokens.
- The UI remains content-first, keyboard accessible, compact in narrow columns, and leaves enough area for reading.
- D5 acceptance does not complete the still-pending D4 Bluesky/Reddit live workflows or imply Product GO.

Owner-approved D5.1 design-review defaults are: HTTPS-only, no authenticated feeds, no remote images or article-body scraping, 30-minute automatic refresh default (5 minutes to 24 hours or Off), active-workspace feeds only, max two concurrent fetches, 2 MiB response cap, 200 cached entries/feed, 4 KiB summary cap, and 25 MiB aggregate cache. They remain adjustable during product review. Acceptance is pending implementation and evidence.

## 10. Risks and unresolved decisions

| Issue | Proposed handling / decision needed |
|---|---|
| Latest candidate MSRV and feature-expanded dependencies | Fetch exact crate metadata, run `cargo metadata`, inspect `cargo tree -e features`, audit licenses/advisories, and build with the project's approved toolchain before pinning. |
| DNS pinning with ureq 3.6.0 | Its documented resolver extension is unversioned. Prove resolved-peer pinning without bypassing TLS hostname validation; otherwise use a WinHTTP spike. This is a blocking security gate. |
| Windows system proxy | Proxy routing can make local DNS/IP filtering incomplete. Decide whether first version is direct-only or implement a system-proxy-aware restriction that proves the final destination. |
| HTTP feed support | Recommend HTTPS-only initially; owner may decide whether explicitly opted-in plain HTTP is worth the risk. Never auto-downgrade HTTPS. |
| HTML summaries to plain text | Select a maintained converter with compatible license and modest dependency footprint, or show an explicit unavailable summary state. No raw HTML rendering. |
| Cache retention and refresh defaults | Owner-approved design-review defaults are recorded above; exact cache eviction and refresh-on-resume behavior still need product review. |
| Automatic refresh on metered/offline networks | Default is active-workspace-only; decide whether refresh should pause on battery saver/metered connections and how failures back off. |
| Authenticated feeds | Not supported in this design. Do not store feed passwords, cookies, or auth headers. A later requirement needs a separate security review. |
| Platform/build reproducibility | Newest crates are recent; maintain exact lockfile pins and re-run advisories/build tests before future updates. |
| Reading-position persistence | Stable entry keys are designed for later use only. No read state, scroll restoration, sync, or GitHub Issue #2 implementation is included. |

## 11. Approval gate

Review this design as three independent decisions:

1. **Architecture and security:** approve the no-capability local feed-view model, fetch boundaries, DNS pinning requirement, and fallback trigger.
2. **Dependencies:** approve or reject the `feed-rs 3.1.0` and `ureq 3.6.0` candidates after exact MSRV, feature-tree, license, and security confirmation.
3. **UI/UX and product limits:** approve the Add Column option, compact reader concept, HTTPS-only initial policy, summary handling, refresh defaults, and provisional bounds.

The D5.1 review is the next gate. D5.2 and D5.3 require explicit authorization after D5.1 blockers are resolved. D6 technical thresholds, full Edge comparison, outstanding D4 live product acceptance, Product GO, D5 final acceptance, and Phase E remain separate gates.
