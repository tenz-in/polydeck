# Polydeck+ — D5 Compact RSS Implementation Report

**Baseline:** `51404e9`  
**Date:** 2026-12-06  
**Scope:** Owner-approved compact D5.1/D5.2/D5.3 package. Windows desktop only.  
**Decision:** D5 implementation is ready for review; product use remains gated on essential runtime validation described below. D4 live product acceptance remains pending; Product GO is not claimed.

## Summary

The production application now contains a minimal RSS/Atom column path: add a feed column with an HTTPS URL and editable title, render cached entries as plain text, manually refresh through the approved bounded fetch/parser pool, optionally refresh the active workspace at 30-minute intervals, and open original article URLs in a separate native WebView. The workspace stores only feed settings; normalized entries use bounded local JSON cache files outside the repository. Existing website columns and authenticated profile assignments remain separate.

RSS/Atom is secondary functionality. HTML conversion, remote images, feed discovery, OPML, aggregation, authenticated feeds, read state, ad blocking and reading-position persistence are excluded. HTML summaries are deliberately omitted with an explicit unavailable indicator.

## Dependency and build impact

The isolated D5 spike retains exact pins `feed-rs = 3.1.0`, `ureq = 3.6.0`, `quick-xml = 0.42.0`, and `windows-sys = 0.61.2`. The app consumes the existing spike library rather than reimplementing its parser, URL policy, transport, DNS pinning or worker pool. The root dependency graph now includes those spike crates. `cargo tree -p polydeck-plus` also required moving the root exact `url` pin from 2.5.7 to 2.5.9 because feed-rs 3.1.0 requires `url ^2.5.8`; this was the only existing direct dependency pin changed. The spike-only quick-xml pin remains unchanged and exact. Cargo's resolved Windows release build completed offline.

No fresh network-backed advisory database update was performed in this package. The D5.1C cached advisory limitations remain; a fresh advisory audit is still a D6 requirement.

## Implementation and security boundary

- Workspace format v2 adds `kind` and `refreshMinutes`; v1 website columns migrate to `kind=website`, no feed credentials or session fields are serialized.
- RSS URLs are HTTPS-only, validated with the spike URL policy, and bounded to 2 KiB. Profile assignment is not used for RSS columns.
- The fetch/parser path uses the existing Windows platform TLS verifier, direct transport with proxies disabled, validated/pinned DNS destinations, manually revalidated redirects, bounded streaming bodies, and XML structural preflight before feed-rs. Response compression remains disabled.
- The two-worker/four-queued-job pool, worker child-process resolver and cancellation/lifecycle rules are reused. The release app executable implements the helper subcommand so it does not depend on a separately discovered development helper binary.
- Workspace JSON remains under `%LOCALAPPDATA%`; feed caches are versioned bounded JSON under `%LOCALAPPDATA%\PolydeckPlus\cache\rss`. A duplicate feed copies its cache; stale data remains available after refresh failures. Cache writes use a temporary file and Windows atomic replacement.
- Reader content is a bundled local document rendered with DOM `textContent`; feed HTML is never inserted into the DOM. The RSS reader has no shell capability. Shell commands remain scoped to the exact `shell` webview label.
- The article surface is created lazily in the same Rust-owned column rectangle, has separate per-column WebView2 profile storage, no shell capability or feed DTO, HTTPS-only navigation, and denied popups/permissions. The local reader accepts its exact document route and generation; article links return through a validated local navigation action. Refresh changes the DTO/cache but does not replace an active article.

The source contains the intended article profile isolation and route checks, but a runtime reader→article→Back test and profile-lock cleanup check have not passed. **RSS must remain unavailable for ordinary use until those essential checks and an integrated refresh test pass.** Profile cleanup after WebView2 lock release is currently pending; temporary article directories are under the OS temp directory and not in the repository.

## Test evidence

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| Root app `cargo test --locked --offline` | PASS: 16 tests, including v1 migration, cache safety/round-trip, reader route generation, profile grouping, and workspace validation |
| Isolated D5 spike `cargo test --manifest-path spikes/d5_1/Cargo.toml --offline` | PASS: 32 unit + 4 process/HTTPS integration tests, including DNS pinning, certificate rejection, redirect/timeout/body limits, parser preflight, pool caps and child cleanup |
| Windows release build | PASS: `cargo build --release --locked --offline --bin polydeck-plus` |
| App executable as DNS helper | PASS for protocol smoke: release exe resolved `localhost` only, emitted `::1` and `127.0.0.1`, exited 0 and was reaped. This does not prove a full app refresh. |
| Controlled HTTPS/TLS integration | PASS in spike regression suite; no public feed request made |
| Full native RSS reader UI smoke | PENDING: a UI launch was made without disposable config/profile arguments and opened the default four-column fixture; Windows Security displayed an identity prompt. No credentials or security settings were touched. That launch is invalid evidence and was not retried. |
| Privacy-safe screenshots of RSS reader/themes | PENDING: no screenshot was captured from the synthetic-feed window; the UI launch path requires owner-side dismissal and closure of the unrelated prompt/window before an isolated runtime check can resume. |
| Refresh through integrated app worker and cache update | PENDING |
| Reader/article route, DTO isolation, Back restoration and temporary profile cleanup in a live app | PENDING |
| Packaged installer/helper and actual WebView2 profile shutdown behavior | PENDING for D6 |

The synthetic configuration, profiles and cache for the attempted smoke test were placed under the ignored `target/d5-runtime-smoke/` test tree. The UI launch path omitted those arguments; therefore the running native window cannot be used as an isolated RSS test and no owner profile data should be inspected. The helper's direct protocol smoke used only `localhost`, not a public DNS/network diagnostic.

## Acceptance decision

**PASS:** compilation, core regression suites, dependency integration, workspace migration, cache handling and the spike's validated network/parser controls.  
**PENDING:** integrated native refresh, RSS reader/article runtime isolation and restoration, safe temporary article-profile cleanup, and release packaging.  
**FAIL:** none demonstrated. The UI smoke attempt is invalid/inconclusive, not a product failure.

Accordingly, this package is **not yet D5 GO**. It is submitted at the D5 review gate with essential runtime checks clearly pending. Keep RSS disabled for ordinary use until the bounded helper-backed refresh and reader/article isolation checks pass. D6 retains fresh advisory review, packaged build verification, resource measurement and other outstanding product acceptance; D4 live product acceptance remains pending and no Product GO is claimed.
