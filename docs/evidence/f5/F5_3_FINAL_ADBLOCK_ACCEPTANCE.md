# F5.3 — Final Adblock Integration and Acceptance

**Baseline:** `b14db4b`  
**Review gate:** F5.3 owner review  
**Decision:** Owner functional acceptance is recorded for the observed Reddit ad-blocking session. Overall F5 technical acceptance remains **PENDING**; this evidence does not establish general blocking effectiveness or pass the existing application-level release gates.

## Owner functional acceptance

The owner directly launched the production review executable, enabled ad blocking, and observed no Reddit advertisements during their browsing test. Record **PASS — owner functional acceptance** for Reddit blocking including the integrated cosmetic feature. The test did not isolate network blocking from CSS hiding or establish a broad effectiveness rate. No universal guarantee is claimed. Per owner decision, Bluesky-specific advertising tests are excluded from remaining F5 scope.

## Review launcher diagnosis and correction

The disposable launcher writes a `review-run.json` file before launching the executable. The app's `validate_review_roots` requires the manifest's protocol field `mode` to equal exactly `editable-eight-column-review`. The previous F5.2D script instead wrote the selected mode (`ads-css-enabled` or `ads-css-disabled-baseline`) into that field. The app rejected the disposable root binding and returned before creating a window. The test purpose is now written separately as `reviewPurpose`, while the required protocol mode and all four isolated effective roots are preserved. A Node regression test checks this contract.

The corrected script was parsed and its regression test passed. Attempting `powershell -NoProfile -File scripts/run_f5_2d_reddit_review.ps1` in this environment was denied by the machine's PowerShell execution policy. No policy was changed or bypassed. Therefore, post-fix launcher window creation is **PENDING runtime verification**, despite the source-level root cause being identified and corrected. The owner previously confirmed direct executable launch works.

## Automatic list updates

The existing manual update flow remains. An optional `autoUpdateFilterLists` preference was added to the existing filtering settings and defaults to **off**; older configuration files deserialize with it off. When enabled, one process-local worker:

- Checks the last successful list-generation timestamp and performs a check immediately when no successful update exists or the last success is at least 24 hours old.
- Runs the existing bounded HTTPS updater on a worker thread, outside WebView2 callbacks.
- Checks again 24 hours after success; after failure it backs off for 24 hours to avoid a retry loop.
- Shares the same nonblocking update mutex with manual updates, so there is at most one update operation at a time.
- Retains the existing size, timeout, metadata and same-origin redirect validation, off-callback compilation, atomic activation, last-known-good generation and bundled snapshots.

No Windows service or additional dependency was introduced. The Settings dialog continues to show source, list version and last successful update time. The UI exposes one opt-in automatic-update checkbox and retains the manual Update Filter Lists action.

Automated schedule, lock, default-off and backwards-deserialization tests pass. A live download, last-success status update in a running dialog, and shutdown while an update is in flight remain **PENDING**; the earlier environment cannot resolve the required public hosts and no repeated network probe was run without new connectivity evidence.

## Cosmetic security review

### Implemented controls

- Only URL-specific EasyList `hide_selectors` are used. EasyPrivacy rules, procedural actions, scriptlets, exceptions requiring page data, and generic class/ID enumeration are excluded.
- A fixed host-generated wrapper installs or removes one owned style element. Filter data is serialized as CSS text only; the wrapper does not execute filter-list data, read feed content, or expose a page-to-host command bridge.
- The generated declaration remains fixed to `display: none !important`. Selector count, individual length and stylesheet output are bounded. Delimiters, comment tokens, control characters, unsupported leading at-rules, backslashes and whitespace-padded selectors are omitted; aggregate overflow fails open.
- Only credential-free HTTPS domain URLs on the default port are eligible. Local/development and IP-literal URLs are rejected. Page-load URL/current WebView URL equality is checked natively; the host wrapper checks top-frame and exact `location.href` before changing the style.
- Block Ads controls cosmetics. Tracker-only mode does not. Disabled column policy and exact-origin exceptions suppress the stylesheet. Preference changes refresh the active document without reloading it.
- CSP is not bypassed. If the site rejects an inline style element, the page remains unstyled. No remote capability or Tauri command was added.

### Explicit CSS parser deviation

F5.2D deliberately did **not** enable `adblock`'s optional `css-validation` feature or add a direct CSS parser dependency. The reviewed implementation uses conservative character/delimiter restrictions, fixed declarations, bounded output and browser CSS parsing instead. Five of 435 bundled EasyList Reddit selector candidates are omitted by these restrictions. This avoids introducing the previously unreviewed parser dependency set, but it is not equivalent to host-side selector grammar validation. A malformed selector is expected to be ignored by the browser; parser-validation parity remains a documented limitation for the final release review.

### Navigation generation limitation

The pinned Tauri `PageLoadPayload` exposes the URL and Started/Finished event but not a monotonic document/navigation generation. The current URL checks stop stale different-URL callbacks, but do not distinguish two document generations that use the same exact URL. Because the operation only changes non-privileged CSS in the top-level page, the residual effect is visual styling rather than host capability access. Exact same-URL race behavior remains **PENDING** runtime validation and must not be described as generation-token protection.

### CSP and profile boundaries

Remote website WebViews remain unprivileged. Filter data and accounts are not inspected; no credentials, cookies, post contents, request URLs, or page-derived selectors are recorded. Existing exact-origin exceptions remain. CSS rules are not injected into shell/dialog/reader origins or subframes. No website identity spoofing, security bypass, or arbitrary JavaScript execution was added.

## Performance assessment

The existing release engine-build test was run five times in separate optimized test processes after adding the CosmeticOnly engine. It measured all three compiled engines together (ad network, tracker network, cosmetic), not the incremental engine in isolation:

| Metric | Previous five-run median | F5.3 five-run median | Change |
|---|---:|---:|---:|
| Filter-engine build | 90 ms | 111 ms | +21 ms |
| Process working-set delta | 9,531,392 B | 11,919,360 B | +2,387,968 B |
| Process private-commit delta | 5,197,824 B | 7,200,768 B | +2,002,944 B |
| Matcher p95 | 8 µs | 7 µs | Within sample variation |
| Matcher throughput | 122,659 requests/s | 126,422 requests/s | Within sample variation |

The benchmark's `private_commit_delta_bytes` is the Windows private-commit counter; it is not a full app private-working-set measurement. These results isolate filter-engine compilation only. They do not satisfy full cold/warm app startup, WebView2 callback latency, four/eight-view CPU/memory, update replacement during active browsing, normal shutdown, or process-family cleanup. Raw records: [F5_3_ENGINE_BUILD_SAMPLES.txt](F5_3_ENGINE_BUILD_SAMPLES.txt); baseline: [F5_2B_MATCHER_RELEASE_SAMPLES.txt](F5_2B_MATCHER_RELEASE_SAMPLES.txt).

## Validation matrix

| Check | Result |
|---|---|
| Owner observed no Reddit advertisements with Block Ads enabled | PASS — owner functional result; no universal claim |
| Bluesky advertising tests | Excluded by owner decision |
| F5.2D launcher manifest/root contract | PASS — corrected source + regression test |
| Post-fix launcher opened a window | PENDING — PowerShell execution policy blocked script-file launch; no bypass |
| Automatic update default off, 24-hour due calculation and persistence migration | PASS — automated |
| Manual/automatic update concurrency exclusion | PASS — automated lock test |
| Live official list update and active status refresh | PENDING — network unavailable in execution environment |
| CSS bounds, policy, exception and URL gates | PASS — automated/source |
| CSS grammar parser equivalence | DEVIATION — not implemented; conservative restrictions documented |
| Exact same-URL navigation-generation race | PENDING — Tauri payload lacks generation identifier |
| CSP behavior on Reddit | PENDING — host runtime |
| `cargo test --offline` | PASS — 59 application tests plus one metrics test; launcher target has zero tests |
| `node --test tests/web/*.test.cjs` | PASS — 13/13 |
| Release build | PASS — see executable below |
| Fresh online advisory audit | PENDING — prior advisory DB/network access was blocked; no dependencies changed |

## Release review executable

Repository-relative path: `target/f5_3_review_build/release/polydeck-plus.exe`. SHA-256: `73D8549CC7C346BA93F5B47A36CC936A9D2A1FC4D01C2CE496E6A1469E00AC71`. The launcher targets this release build and writes only under fresh `target/f5_2d_reddit_review/...` config/profile/cache/diagnostic roots. On a host where script execution is permitted, launch the CSS-disabled baseline with `& .\scripts\run_f5_2d_reddit_review.ps1` and enabled blocking with `& .\scripts\run_f5_2d_reddit_review.ps1 -BlockAds`. This environment blocked script-file execution by its local policy; do not use an execution-policy bypass. The post-fix window launch remains pending owner/runtime verification.

## Acceptance recommendation

**Owner functional acceptance:** PASS for the observed Reddit browsing session.  
**Technical acceptance:** PENDING.  
**Overall F5 acceptance:** PENDING.

Blocking criteria include live updater runtime, PowerShell launcher runtime, host settings/exception persistence and recovery, CSP/runtime navigation checks, full WebView2 callback and multi-view performance/lifecycle, and a fresh dependency advisory audit. Existing F4 and Windows release acceptance criteria remain mandatory. No F6 work is authorized or started.

