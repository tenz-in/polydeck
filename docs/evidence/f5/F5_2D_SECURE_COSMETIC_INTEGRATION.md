# F5.2D — Secure Cosmetic Filtering Integration

**Baseline:** F5.2C owner-approved CSS-only exception; production change package in progress.  
**Review gate:** Owner review required.  
**Status:** Production integration and automated validation complete; hosted Reddit runtime comparison pending because this execution environment denied DNS resolution.

## Decision and scope

The owner authorized a narrow CSS-only exception. Production cosmetic filtering is tied to the existing **Block Ads** preference; there is no second setting. The default remains off. The change does not enable tracker cosmetics when only Block Trackers is enabled.

The implementation uses the existing pinned `adblock = 0.13.6`, `EasyList`, `ureq`/updater and atomically replaced filter generation. It adds no dependency, command, capability or production profile/configuration migration. `Cargo.toml` and `Cargo.lock` are unchanged. The resolved `adblock` features remain `embedded-domain-resolver` and `full-regex-handling`; the optional `css-validation` feature was not enabled. Network request matching remains unchanged. The owner-approved D5.1 bounded network/parser components and F5.2B update mechanism are not redesigned.

## Production behavior

- `RuleTypes::CosmeticOnly` builds a separate EasyList engine from the same active list generation used by network filtering. EasyPrivacy is not used for cosmetic rules.
- Only `hide_selectors` returned for the current top-level document URL are considered. Procedural actions, scriptlets, exceptions requiring page-content inspection, generic class/ID enumeration and page-derived data are ignored.
- The only generated declaration is fixed: `display: none !important`. Filter-list declarations are never accepted.
- CSS is requested only for a credential-free HTTPS URL with a domain hostname, default HTTPS port, and a non-local/reserved development hostname. IP literals, local fixture origins, HTTP pages, shell routes and non-default ports fail open.
- The effective state follows the existing global Block Ads preference, the existing inherited/enabled/disabled column policy, and exact-origin exceptions. A disabled override or exact-origin exception removes Polydeck's owned style. Changing Settings refreshes active website documents without reloading them. Column policy and exception changes retain their existing reload behavior.
- Application code applies the stylesheet only after a finished top-level page load and checks the Tauri page-load URL against the current WebView URL. The evaluated code repeats an exact `location.href` check and top-frame guard. It performs no DOM reads, content extraction, telemetry, IPC or page-to-host messaging.
- When Block Ads is off, the owned style element is removed. A CSP that blocks style insertion is not bypassed. CSS selectors naturally apply to later matching light-DOM elements; Shadow DOM remains outside this mechanism.

### Bounds and fail-open rules

- At most 512 unique selectors per document.
- At most 2 KiB per selector.
- At most 64 KiB of generated CSS.
- Selectors containing braces, semicolons, control characters, comment delimiters, unsupported leading at-rules, backslashes, or surrounding whitespace are omitted as whole selectors. Reddit's bundled EasyList query returned 435 candidates, of which five were rejected by this conservative syntax policy; the remaining selectors fit the output bound. There is no truncation of a selector or partial application after aggregate output overflow: too many candidates or a stylesheet over the limit fails open for that document.

These bounds are conservative implementation limits rather than a CSS grammar validator. CSS parsing remains the browser's responsibility, and malformed selector behavior is fail-open. The action is fixed and no arbitrary declarations or at-rules can be supplied by a list. CSS cannot cross the existing shell capability boundary; external website WebViews still receive no Tauri command permissions.

**Implementation detail:** applying/removing the owned `<style>` element uses a fixed host-generated JavaScript wrapper through Tauri `Webview::eval`. This is the narrowly approved CSS-only mechanism, not arbitrary website JavaScript injection: filter-list data is serialized only as a CSS string and assigned to `textContent`; no rule data is concatenated into executable code, no website code is evaluated, no DOM/feed content is collected, and no host bridge is exposed. The wrapper only checks the current URL/top frame and manages Polydeck's one style element. This is still a document modification and remains subject to the owner's CSS-only exception; it is not generalized into an injection API.

Enabling this path builds and retains a third `Engine` for cosmetic rules alongside the existing ad-network and tracker-network engines. Startup time and resident-memory delta for that engine were not isolated in this package; they remain part of the existing F5.2B performance gate. No matcher/callback thresholds are waived.

## Disabled-CSS baseline

**Automated PASS:** with Block Ads disabled, `cosmetic_stylesheet_for` returns no stylesheet even when a cosmetic engine is loaded. Tracker-only mode also returns none. A disabled column override and an exact-origin exception return none. The UI continues to expose only the existing Block Ads checkbox.

**Hosted baseline PENDING:** the execution host could not resolve `www.reddit.com` (`Resolve-DnsName` returned a Windows access-denied error). No hosted page was loaded and no CSS-on/off visual comparison is claimed. The owner-side script below runs two fresh disposable comparisons.

## Security validation

| Check | Result | Evidence |
|---|---|---|
| No arbitrary list-provided CSS declaration | PASS — automated | Generated rules always use the fixed `display: none !important` declaration; braces/semicolons and at-rule injection probes fail closed or are omitted. |
| Scriptlet/procedural filter execution | PASS — source/API boundary | Only `hide_selectors` is read; no injected scripts, procedural actions, or class/ID selector API is called. |
| HTTPS/top-level/external URL gate | PASS — automated/source | Rejects HTTP, local fixture/shell hosts, IP literals, credential URLs and non-default ports. |
| Navigation race | PASS — source guard | Page-load URL/current WebView URL equality plus exact `location.href` and top-frame checks. A stale callback becomes a no-op. |
| Preference, override and exception semantics | PASS — automated | Block Ads gates CSS; tracker-only does not; disabled override and exact-origin exception disable it. |
| Dynamic content | PASS — owner synthetic prototype / CSS semantics | Owner previously observed a delayed synthetic element hidden with the approved prototype. Production hosted behavior still requires review. |
| CSP handling | PASS — policy; runtime site coverage PENDING | No CSP bypass; pages that disallow inline style may remain unstyled. |
| Remote capabilities / command permissions | PASS — regression test | No new command or capability. Existing command-capability audit remains passing; remote views remain unprivileged. |
| Cookies, credentials, post bodies, browsing telemetry | PASS — source review | Not read, stored, logged or transmitted by this feature. |
| Actual production WebView CSS injection/removal | PENDING — owner runtime | Agent-side UI/network environment cannot load Reddit; host script provided below. |

## Reddit compatibility

**Filter-data PASS:** the pinned EasyList cosmetic engine returns 435 URL-specific selectors for `https://www.reddit.com/r/popular/`. The existing F5.2C probe found Reddit-relevant promoted/ad selector categories in the bundled list. The new production unit test confirms a bounded stylesheet is produced from the production engine path and contains the fixed hide declaration.

**Hosted Reddit comparison PENDING:** no live DOM, sponsored-post behavior, ordinary-content false positives, navigation, scrolling, or recovery was inspected. This environment failed at DNS resolution before an HTTPS request could be made. This is an environment blocker and not evidence for or against Reddit compatibility. Do not solve challenges or sign in during the owner test.

## Tests and build

- `cargo fmt --all -- --check`: PASS.
- `cargo test --offline`: PASS — 56 application tests, plus the repository's binary/spike test targets (one test in `phase_c_metrics`; the launcher target has zero tests).
- Focused cosmetic policy/security tests: PASS — disabled baseline, tracker-only mode, global Block Ads, per-column override, exact-origin exception, HTTPS/local/IP/port rejection, fixed CSS action, malicious CSS syntax rejection and bounds.
- Bundled Reddit selector test: PASS — CSS-only engine returns non-empty output below 64 KiB for Reddit. Five of 435 candidates are omitted by selector syntax bounds.
- `node --test tests/web/*.test.cjs`: PASS — 12/12, including capability/command permission regression checks.
- `cargo build --release --offline --target-dir target/f5_2d_review_build --bin polydeck-plus`: PASS. Review executable: `target/f5_2d_review_build/release/polydeck-plus.exe` (SHA-256 `342eafbb4c1e0cc1b3aacd4ac3fe2b6889d11ac63898f1ec5618b72b8544f011`).
- PowerShell parser check for the owner review launcher: PASS.
- Live WebView2/CSP/Reddit display: PENDING owner-host comparison.

## Owner-host comparison

Build from the repository root:

```powershell
cargo build --release --offline --target-dir target/f5_2d_review_build --bin polydeck-plus
```

Run the disabled baseline, close Polydeck+ normally, then run enabled mode:

```powershell
.\scripts\run_f5_2d_reddit_review.ps1
.\scripts\run_f5_2d_reddit_review.ps1 -BlockAds
```

Each invocation creates a unique isolated configuration and WebView2 profile root beneath `target/f5_2d_reddit_review`. The first run is the CSS-disabled baseline; the second has Block Ads enabled, which enables both existing network ad rules and the new cosmetic selectors. The controlled review page is unauthenticated `https://www.reddit.com/r/popular/`. Do not sign in, solve challenges, click post actions, or use personal profiles. Compare whether promoted cards disappear while ordinary content, images, navigation and scrolling remain usable. Test the existing per-column disable and exact-origin exception if desired; those actions reload according to their existing behavior. Close each app normally. The script does not change `LOCALAPPDATA` or existing browser data.

## F5.2D gate assessment

**Implementation recommendation:** CONDITIONAL GO to owner review. The production integration is bounded and covered by automated tests, but owner-host evidence is still required for actual WebView2 style insertion/removal, CSP behavior and Reddit compatibility/false positives. No Product GO or overall F5 acceptance is claimed.

**Remaining F5 criteria:** broader real-site comparisons, preference persistence in a running host app, update runtime/provenance review, current advisory refresh, WebView2 callback/memory/CPU/shutdown benchmarks, multi-view list replacement and owner review remain pending under F5.2B and the Phase F release ledger.

