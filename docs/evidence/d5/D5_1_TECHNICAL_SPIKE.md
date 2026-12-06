# D5.1 — Dependency Confirmation, Network Security and Parser Spike

> Historical D5.1 snapshot from commit `eb12c8b`. D5.1B follow-up results, corrected relative redirects, controlled HTTPS evidence, and the current blocking acceptance ledger are in [D5_1B_SECURITY_HARDENING.md](D5_1B_SECURITY_HARDENING.md). Do not use this snapshot's earlier pending test states as the current result.

**Status:** Review package prepared; **D5.2 recommendation: NO-GO pending blocking evidence**

**Run date:** 2026-12-06

**Baseline:** commit `03346c9`; Windows 11 Home 25H2 x64; `rustc 1.99.1`, `cargo 1.99.1`

**Production changes:** none. This spike is a separate crate under `spikes/d5_1`, not in the app workspace. It does not read or modify WebView profiles, user workspace JSON, or live website columns.

## Decision summary

The exact approved candidate pins resolve and compile in isolation. The feature-minimized fetch configuration selects Windows native TLS (Schannel) and platform certificate roots, disables automatic proxies and ureq's cookie/compression features, and does not add a direct dependency beyond the two approved candidates. Twelve deterministic unit tests pass for URL/IP policy, size caps, parser normalization and the bounded worker queue. `cargo audit` reports no RustSec advisories in the resolved lockfile.

That is not enough to authorize production integration. The actual connection path has not yet been exercised against a controlled HTTPS endpoint to prove the socket peer is the exact validated DNS answer while TLS still verifies the original hostname. The `ureq` custom resolver/connector API is unversioned. The parser has a 2 MiB byte cap, but this spike has not established hard limits for XML nesting, attributes, entry count during parsing, or parser CPU. These are blocking D5.2 security/robustness gates. No public network diagnostic was retried; the host-side network path was not changed.

**D5.1 recommendation: NO-GO for D5.2 until the controlled HTTPS proof and parser structural bounds pass, or a reviewed alternative is approved.** This is not a rejection of the approved architecture or of the candidate crates in isolation. The WinHTTP fallback remains the approved network alternative if ureq cannot meet destination pinning safely.

## Dependency metadata and build

| Package | Exact result from downloaded package metadata | Feature/build result |
|---|---|---|
| [`feed-rs = 3.1.0`](https://docs.rs/crate/feed-rs/3.1.0) | MIT; Edition 2024; package manifest has no `rust-version` declaration (so an exact MSRV is **unknown**, not inferred from a successful build). | `default-features = false`; normal dependencies include `jiff`, `mediatype`, `quick-xml 0.42.0`, `regex`, `serde`, `serde_json`, `siphasher`, `url`, `uuid`. Optional `ammonia` is not built because `sanitize` is disabled. |
| [`ureq = 3.6.0`](https://docs.rs/crate/ureq/3.6.0) | MIT OR Apache-2.0; Edition 2024; declared MSRV 1.85. | `default-features = false, features = ["native-tls"]`. Selected runtime config explicitly chooses `TlsProvider::NativeTls` and `RootCerts::PlatformVerifier`; on Windows this routes through Schannel/platform trust. The feature closure includes `native-tls-no-default`, `_tls`, and `native-tls-webpki-roots`; the webpki roots package is present in the graph even though runtime configuration chooses platform roots. |

The project host toolchain is Rust/Cargo 1.99.1. The isolated package built and ran under that toolchain; that validates compatibility with this pinned environment, not `feed-rs`'s minimum supported compiler. Existing production `Cargo.toml` and lockfiles remain unchanged.

The isolated lockfile resolves **118 registry packages** (119 total nodes including the local spike crate); the host's normal dependency tree contains **96 unique registry packages**. There are exactly **two direct runtime dependencies**. The complete `cargo tree -e features` output is checked in at [`cargo-tree-features.txt`](cargo-tree-features.txt). Conditional target packages explain the larger lockfile count. This is a substantial graph for two direct dependencies and should be measured in D5.3 before retaining the combination.

The resolved license expressions include permissive MIT, Apache-2.0, BSD-3-Clause, Unicode-3.0, CDLA-Permissive-2.0, Unlicense, and `Apache-2.0 WITH LLVM-exception`; the only LGPL-containing expression is an OR choice (`MIT OR Apache-2.0 OR LGPL-2.1-or-later`), so a permissive option is available. No GPL-only dependency was found. This is a metadata compatibility review, not legal advice; preserve each crate's required notices when packaging.

### RustSec and maintenance

`cargo audit 0.23.0 --file spikes/d5_1/Cargo.lock`, using the refreshed advisory database on 2026-12-06, scanned 119 dependency nodes and reported **zero known vulnerabilities**. This result applies to this exact lockfile snapshot and should be repeated for any lockfile update. The selected `quick-xml 0.42.0` is newer than the affected versions in RustSec's 2026 duplicate-attribute CPU and namespace-allocation advisories ([RUSTSEC-2026-0194](https://rustsec.org/advisories/RUSTSEC-2026-0194.html), [RUSTSEC-2026-0195](https://rustsec.org/advisories/RUSTSEC-2026-0195.html)); a clean advisory scan does not establish parser resource bounds.

## Network security test matrix

| Requirement | Result | Evidence / remaining work |
|---|---|---|
| HTTPS-only URL policy, no userinfo, port 443 only | **PASS — unit** | 11-test suite exercises allow/deny cases. |
| Reject private, loopback, link-local, multicast, documentation and selected special IPv4/IPv6 destinations | **PASS — unit policy only** | Table-driven address tests; mixed public/private answer sets and an over-cap answer set are rejected. Confirm and extend special-purpose ranges during controlled resolver tests. |
| DNS rebinding protection at actual connection boundary | **PENDING — BLOCKING** | `PinnedPublicResolver` resolves once, rejects a mixed or oversized answer set, and returns the validated `ResolvedSocketAddrs` object to ureq's connector. No controlled live socket test has verified the connector dials those exact addresses without another DNS lookup. ureq labels resolver/transport APIs unversioned; if this behavior cannot be proven, stop ureq and evaluate WinHTTP. |
| Preserve URL hostname for SNI/certificate hostname validation while pinning destination IP | **PENDING — BLOCKING** | Code leaves the HTTPS URI authority unchanged while injecting resolved addresses; agent configuration selects native TLS/platform roots. No controlled handshake has confirmed both the socket peer and hostname failure/success behavior. |
| Windows platform TLS and hostname verification | **PARTIAL** | Windows `native-tls`/Schannel feature is selected and configuration test asserts `NativeTls` plus `PlatformVerifier`; there has been no TLS handshake test. |
| Proxy environment isolation / direct-only first version | **PASS — configuration; runtime pending** | `.proxy(None)` is asserted; `win-system-proxy` and SOCKS are absent. Environment-variable/system-proxy behavior still requires a controlled local test proving no proxy is consulted. No system proxy or DNS settings were changed. |
| Bounded streaming response read | **PASS — unit** | Declared and streaming response sizes above 2 MiB are rejected using `Read::take(limit + 1)`. No controlled server exercised chunked transfer yet. |
| Request timeouts and total refresh deadline | **PARTIAL** | Config sets 15 s global, 3 s resolve, 5 s connect/response, and 10 s body limits; each redirect request receives only the remaining time against a 15 s aggregate deadline. Slow-server deadline behavior remains untested. |
| Manual redirects; revalidate every destination; no HTTP downgrade | **PARTIAL** | Automatic redirects set to zero; unit policy accepts only absolute HTTPS targets and applies URL/IP validation. Relative `Location` values are currently rejected (compatibility limitation); multi-hop/loop/response lifecycle has not been exercised against a fixture. |
| No cookies/authentication data | **PASS — feature/config review** | ureq cookies feature is absent; no cookie jar or credential headers exist in the harness. No website profile or credential source is connected. |
| Automatic decompression disabled | **PASS — feature/config review; response pending** | gzip is absent; request sends `Accept-Encoding: identity` and non-identity `Content-Encoding` is rejected. No fixture server tested compressed response handling. |
| Maximum two concurrent fetches and bounded queue | **PARTIAL** | Unit tests prove the harness pool runs at most two jobs and rejects queue overflow. However, ureq `DefaultResolver` spawns a detached helper thread for each timed DNS call; on timeout, that helper can outlive the bounded worker. This means total resolver thread count is not yet proven bounded. See the pinned source [resolver.rs](https://docs.rs/crate/ureq/3.6.0/source/src/unversioned/resolver.rs). A cancellable Windows resolver or validated WinHTTP path is required before production integration. |

**Network test environment:** only package registry access was allowed for candidate metadata/build/audit. No public feed URL was queried. No denied host-side DNS/HTTPS diagnostic was repeated. Controlled HTTPS fixture validation is **PENDING** and must happen on the Windows host in a local test harness before D5.2.

## Parser security test matrix

| Requirement | Result | Evidence / remaining work |
|---|---|---|
| RSS 2.0 and Atom 1.0 | **PASS — fixture unit** | Embedded fixtures parse; Atom namespace, links, date and title are normalized. |
| Unicode, dates and missing optional fields | **PASS — limited fixtures** | Unicode title, publication date, absent title fallback, and absent date are covered. Broader date variants/namespaces still need corpus tests. |
| Stable entry IDs | **PASS — limited fixtures** | Provided IDs are namespaced by feed URL; feed-rs's deterministic link-derived IDs remain stable across fixture reparses; UUID-generated fallback IDs are replaced with a feed/title/date tuple. Collision behavior for duplicate titles/dates needs product-level review. |
| Plain-text and HTML summaries | **PASS — safe omission behavior** | Plain text is retained up to 4 KiB; HTML summaries are omitted and flagged. RSS description fields may be tagged as HTML by the parser and therefore omitted. No raw feed HTML reaches a WebView. |
| Malformed XML, unsupported JSON Feed, input >2 MiB | **PASS — fixture/unit** | Malformed XML and JSON Feed reject; oversized bytes are rejected before parse. |
| DTD/external entities/entity expansion | **PARTIAL** | A small internal DTD entity fixture does not yield expanded attacker-controlled content. External-entity and bounded expansion attack fixtures have not been exercised; no external resolution configuration is exposed in this parser call. |
| Excessive nesting/attributes, entry-count amplification and parser CPU/memory ceilings | **PENDING — BLOCKING** | Only raw input size is capped. `feed-rs` returns a complete parsed feed before this harness truncates output to 200 entries; it does not enforce the requested pre-parse depth, attribute-count, entry-count or CPU budget here. Add a reviewed streaming XML preflight/limits, or demonstrate safe parser bounds before D5.2. Avoid turning arbitrary sync parsing into an unbounded worker stall. |
| DTO field normalization | **PARTIAL** | HTML is omitted and summary text is capped; entry title, feed/source text, article URL and external identifier lengths are not yet independently capped. Bound these before cache/UI integration. |

### HTML-to-text recommendation

The current safe default is to show text/plain summaries and a clear “HTML summary unavailable” state with the original article link. Do not add a converter as part of these two approved runtime dependencies. An evaluated candidate is `html2text 0.17.4`: MIT, declared MSRV 1.85, no default optional features, but it brings `html5ever`, `tendril`, `thiserror`, `unicode-width` and a sizeable parser graph. Its recent changelog includes fixes for malformed CSS infinite loop and nested/table panics ([package docs](https://docs.rs/crate/html2text/latest), [changelog](https://docs.rs/crate/html2text/latest/source/CHANGELOG.md)). That establishes suitability for a separately reviewed prototype, not bounded CPU/memory for arbitrary summaries. If product review requires HTML summaries, request separate dependency approval, audit its feature tree, cap input/output, and test malicious nesting before adopting it.

## Resource and worker observations

- Debug `cargo test` for the isolated crate passed in under one second after compilation; this is not a production binary-size or feed parsing benchmark.
- Two direct dependencies resolve to a 118-package lock graph (119 including the local crate); 96 unique packages are active in the host normal tree. Conditional cross-platform TLS packages inflate the lockfile. The release artifact and RSS memory overhead were not measured.
- Worker pool is fixed-size with bounded queue; requests have explicit timeouts. But ureq's own timed default DNS resolver spawns detached OS threads, so repeated slow lookups could outlive and accumulate beyond the worker bound. Parsing currently runs synchronously inside a worker with no parser-level deadline or structural work budget. These are robustness gaps, not verified resource guarantees.
- No profiles, authentication state, credentials, personal workspace files, or website content were opened by the spike.

## Reader/article isolation refinement for D5.2

Use **two native surfaces within one Rust-owned RSS column rectangle**, not a single WebView that changes from local data reader to remote article. Surface A is a bundled reader document on one exact allowlisted route. It is not a privileged shell route, receives no shell Tauri commands, and accepts DTOs only when native navigation state confirms the exact reader URL and the current document-generation token. A navigation start invalidates queued DTO deliveries; serialized DTOs are data, never executable markup.

Surface B is a different WebView instance for original article navigation. It has no shell capability, no feed DTO bridge, no local/file origin access, no popup or permission grants, and a dedicated temporary profile/user-data root that is not shared with Bluesky, Reddit, or generic website columns. This separates any article-site storage from platform sessions and feed data. The temporary article profile is removed only after its WebView is destroyed and profile lock/process cleanup is confirmed. Authenticated/private RSS feeds remain unsupported. The RSS reader stays alive but hidden while an article is open; Back restores it without navigating it. Refresh may update Rust/cache state but cannot replace or navigate the active article. Article and reader surfaces use the same Rust-computed geometry. If framework lifecycle/API constraints cannot enforce that model and the generation gate, D5.2 remains blocked.

## Acceptance ledger

| Gate | Status |
|---|---|
| Exact approved dependency pins, feature configuration and Windows host build | **PASS** |
| License metadata review | **PASS — permissive expressions available; preserve notices** |
| Refreshed RustSec scan of exact lockfile | **PASS — zero known advisories reported** |
| RSS/Atom fixture parsing and safe HTML omission | **PASS — limited unit corpus** |
| URL/IP/body/worker policy unit checks | **PASS — policy code only; DNS helper lifecycle partial** |
| Actual connection-level DNS destination pinning + hostname validation | **PENDING — BLOCKING** |
| Controlled HTTPS timeout/redirect/proxy/compression integration matrix | **PENDING** |
| Parser structural resource limits and adversarial corpus | **PENDING — BLOCKING** |
| D4 live product acceptance / Product GO | **PENDING; unchanged** |
| D5.2 authorization | **NOT AUTHORIZED; wait for D5.1 review** |

## Existing application regression check

`cargo test --locked` at the repository root passed **12 tests, 0 failed**. This confirms the production app regression suite remained green; the isolated spike is not part of the production workspace and no production dependency/profile/config file changed.

## Reproduction

From repository root on Windows with Rust 1.99.1:

```powershell
cargo test --locked --manifest-path spikes/d5_1/Cargo.toml
cargo tree --locked --manifest-path spikes/d5_1/Cargo.toml -e features
cargo audit --file spikes/d5_1/Cargo.lock
```

The spike is deliberately not a Cargo workspace member. The production application dependency manifest and production lockfile are unchanged. `spikes/d5_1/target` is ignored.
