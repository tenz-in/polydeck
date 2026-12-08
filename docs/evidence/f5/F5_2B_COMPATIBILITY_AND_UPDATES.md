# F5.2B — Real-Site Compatibility and Filter-List Updates

**Baseline:** `2f257c5`
**Status:** implementation and automated validation package prepared; owner review gate pending
**Product status:** optional network blocking remains off by default. F5 acceptance, Full Technical GO, Product GO and F6 authorization are not claimed.

## Owner-confirmed F5.2A result

The owner completed the controlled production WebView2 loopback test and supplied:

```json
{"ad":false,"tracker":false,"allowed":true}
{"/fixture.html":1,"/assets/allowed.js":1,"/favicon.ico":1,"/counts":46}
```

Neither synthetic blocked script reached the local fixture server. The allowed resource did. This is **PASS for these exact synthetic requests only**. It does not estimate real-site blocking effectiveness or false-positive rate. See the corrected [F5.2A report](F5_2A_PRODUCTION_ADBLOCK_INTEGRATION.md) and [acceptance ledger](../f4/ACCEPTANCE_LEDGER.md).

## Implementation

### Manual list updater

- Source URLs are fixed to the official EasyList service: `https://easylist.to/easylist/easylist.txt` and `https://easylist.to/easylist/easyprivacy.txt`.
- The updater reuses the already pinned D5 `ureq` client and DNS helper path (`polydeck-d5-1-spike`); no direct runtime dependency or package was added. The client uses Windows platform TLS verification, direct connections with proxies disabled, HTTPS-only requests, validated/pinned destinations, and a bounded helper-process resolution path.
- Both lists are fetched serially. Each fetch has the D5 15-second total deadline and a 4 MiB streamed response limit. Automatic decompression is disabled; non-identity content encodings are rejected. Redirects are accepted only when the host and effective port remain the original official origin. A version/commit mismatch between the two responses rejects the update.
- UTF-8, Adblock Plus list header, exact list title, numeric version and 40-hex upstream commit metadata are checked. Each list is compiled into the existing `NetworkOnly` engines on a blocking worker before activation. No list parser or network work runs inside the WebView2 request callback.
- The app writes content-addressed list pairs under the local config directory and atomically replaces one small manifest using the existing Windows `MoveFileExW` atomic-replace utility. The manifest points to a validated current pair and a previous known-good generation. Corrupt/unavailable current data falls back to the previous pair; if neither validates, the original hash-pinned bundled snapshots are used.
- Engine activation replaces one shared `Arc` pair under a short Rust lock. Existing WebViews keep their policies; later requests see the replacement engine pair. Blocking is still off by default and list updates do not change that preference.
- Settings exposes a manual **Update Filter Lists** action with current source, version and last successful update status. A failed attempt leaves prior active data intact and reports the failure. No scheduled update was implemented.
- The updater and status commands are granted only to the bundled Settings dialog. Remote website WebViews have no new commands or privileges. Filtering remains network-level only; there are no cosmetic rules, scriptlets, website modifications, telemetry or credential access.

### Provenance and authenticity

The official EasyList pages identify the served list format, title, version and upstream commit. The service currently reports version `202612080935`, commit `52f28469625ce6378005af595cd8afbecfbd0b56` for both lists. EasyList's licensing page states the repository contents are dual licensed GPL-3.0-or-later or CC BY-SA 3.0-or-later and gives the requested attribution; the existing notices and attribution are retained. See [EasyList licensing](https://easylist.to/pages/licence.html), [current EasyList](https://easylist.to/easylist/easylist.txt), [current EasyPrivacy](https://easylist.to/easylist/easyprivacy.txt), and the [official EasyList repository](https://github.com/easylist/easylist).

HTTPS platform certificate/hostname validation protects transport to the official host. SHA-256 values detect local cache corruption and identify local bytes. Header commits and version strings are metadata, not signatures. No upstream signature was verified; **publisher-authenticated list updates are not claimed**.

## Automated validation

| Check | Result | Evidence |
|---|---|---|
| Full application unit suite | PASS — 52 tests | `cargo test --offline --bin polydeck-plus`; performance-only guard now applies only to optimized builds, while debug tests retain correctness assertions and report timing diagnostically. The earlier debug failure is preserved below. |
| Command manifest, shell/dialog capability audit and UI regressions | PASS — 12 tests | `node --test tests/web/*.test.cjs`; updater/status commands are Settings-dialog-only |
| Settings JavaScript syntax | PASS | `node --check web/app-dialog.js` |
| Review launcher syntax | PASS | PowerShell AST parse of `scripts/run_f5_2b_compat_review.ps1` |
| Remote-list metadata, format and per-list size checks | PASS — unit | Synthetic malformed/title/oversize records rejected |
| Content-addressed pair loading and hash validation | PASS — unit | Valid synthetic pair compiles; corrupted current bytes select bundled fallback |
| Last-known-good fallback | PASS — unit | Invalid current generation selects the previous validated pair and its timestamp |
| HTTPS same-origin redirect regression | PASS — controlled D5 HTTPS fixture | Existing controlled HTTPS suite exercised same-origin absolute redirects with the stricter path; the D5 transport retains TLS and address pinning tests |
| Production WebView2 loopback | PASS — owner-executed limited cases | Exact flags and server counters above |
| Release review executable | PASS — build | `target/f5_2b_review_build/release/polydeck-plus.exe` |
| Dependency graph | PASS — source/lock review | No new crate added; root continues to consume the pinned D5 `ureq = 3.6.0`, `native-tls` and existing `windows-sys` binding through the already-present spike package |
| Fresh online RustSec advisory audit | PENDING — environment-blocked | `cargo audit` could not lock the default advisory DB under the read-only user Cargo path. Retrying with a workspace-local DB reached `https://github.com/RustSec/advisory-db.git` but DNS resolution failed (`error resolving DNS`, Windows error 11001). No current audit result is claimed. |

## Real-site compatibility and runtime controls

**INCONCLUSIVE in the agent runtime; host compatibility remains PENDING.** The public run launched the release executable with fresh disposable configuration and profile roots. The visible Guardian, The Verge, Reddit, and public Bluesky columns all displayed the German WebView2 DNS error “Die Server-IP-Adresse … wurde nicht gefunden” (`ERR_NAME_NOT_RESOLVED`). No site content loaded, so this says nothing about filtering compatibility or effectiveness. The run does not establish whether DNS failure is specific to this execution environment, host networking, or WebView2. The window was closed normally; its diagnostic trace recorded close request, exit request, and run exit, and the Polydeck executable had no active process afterward. No owner profile or unrelated browser process was touched. No screenshot of personal content exists or is included.

Do not repeat the same agent-side public-site attempt without new network evidence. The disposable launch script configures five unauthenticated public pages: Guardian, The Verge, Reddit `/r/popular/`, the public `bsky.app` profile page, and the EasyList GitHub repository. The host-side comparison remains required: run once with blocking disabled and once with `-FilteringEnabled`; each run gets fresh config and generic WebView2 profile roots. The script leaves `LOCALAPPDATA` unchanged. Do not sign in, solve challenges, bypass paywalls or restrictions, or act on any account. If a site presents a sign-in gate, CAPTCHA, paywall or access restriction, close that column and record it as unavailable.

The two runs are intended for owner review because the automation bridge cannot reliably interact with every native WebView surface, and external DNS did not resolve in the agent run. Normal navigation, images/scripts, scrolling, site behavior, false positives, per-column overrides, exact-origin exceptions, reload/recovery and persistence after restart remain unverified. Public content and request URLs are not written to diagnostics or repository evidence.

The review script is [`scripts/run_f5_2b_compat_review.ps1`](../../../scripts/run_f5_2b_compat_review.ps1). Build and launch:

```powershell
cargo build --release --offline --target-dir target/f5_2b_review_build --bin polydeck-plus
.\scripts\run_f5_2b_compat_review.ps1
.\scripts\run_f5_2b_compat_review.ps1 -FilteringEnabled
```

The script prints each fresh run root and diagnostics path. Close each Polydeck+ window normally before starting the second run. It does not touch the owner's real workspace or browser profiles.

## Performance, lifecycle and safety results

Callback instrumentation records aggregate callback count, cumulative/max nanoseconds and fixed logarithmic buckets; matcher timing has corresponding buckets. These are in-memory numeric aggregates only. Settings shows approximate p50/p95 bucket bounds, mean and maximum without request host/URL, headers, cookies, page content or rule details.

### Comparable five-sample release run

The five sequential release samples execute the unchanged F5.2A benchmark routine: the same pinned EasyList/EasyPrivacy snapshots, same engine construction, the same two synthetic URLs and contexts, 2,048 `should_block` decisions, and the same per-call timer. The benchmark compiles each fresh runtime before its request loop; it does not use an explicit warm-up. Full sample records are in [`F5_2B_MATCHER_RELEASE_SAMPLES.txt`](F5_2B_MATCHER_RELEASE_SAMPLES.txt).

| Metric | F5.2A release baseline (one sample) | F5.2B release (five samples) |
|---|---:|---:|
| Engine build | 88 ms | median 90 ms; range 89–90 ms |
| Matcher p50 | 7 µs | median 7 µs; range 7 µs |
| Matcher p95 | 7 µs | median 8 µs; range 7–8 µs |
| Matcher max | 997 µs | median 978 µs; range 944–1,059 µs |
| Throughput | 125,003 decisions/s | median 122,659; range 121,922–123,265 |
| Build process working-set delta | 9,568,256 bytes | median 9,531,392; range 9,494,528–9,531,392 |
| Build process private-commit delta | 5,226,496 bytes | median 5,197,824; range 5,152,768–5,197,824 |
| Correct synthetic decisions | 2,048/2,048 blocked | 2,048/2,048 blocked in all five runs |

The release results are consistent with the single F5.2A release sample. The existing 10 ms p95 guard passed all five release runs. These are matcher-only test-process measurements, not WebView2 request callback or live-site performance.

### Explicit cold-first and warmed matcher samples

A separate test-only measurement times engine construction, the first request before warm-up, then 256 discarded warm-up decisions followed by 2,048 measured decisions. Across five release runs, engine-build median was 88 ms (86–89 ms), first-match median was 521 µs (445–811 µs), and warmed matcher p50 median was 7 µs. Warmed matcher p95 median was 7 µs (7–10 µs); max median was 19 µs (16–65 µs). All 2,048 measured decisions were blocked correctly in every run. This isolates the cold first call from the warmed distribution; it still does not include COM dispatch or page/rendering overhead.

### Debug guard investigation

The preserved pre-follow-up debug failure was: engine build 2,368 ms, p50 8,938 µs, p95 11,006 µs, max 28,779 µs, and 113 decisions/s. It exceeded the 10 ms p95 assertion in a debug (`cargo test` default) build, while the same release-mode routine measured a 7–8 µs p95 across five runs. The performance threshold is therefore not appropriate as an unconditional assertion in an unoptimized test build. The test-only change now keeps correctness assertions in both modes, reports debug timing, and applies the unchanged 10 ms guard only in optimized builds. The original debug failure remains documented; no performance threshold was relaxed for release.

The required enabled/disabled multi-view comparison has **not** been measured. Complete WebView2 callback distributions, attributable engine memory, startup cost, sustained CPU, concurrent views, replacement during browsing, and normal shutdown/process-family cleanup remain **PENDING**. A current online advisory database refresh also remains pending.

## Update schedule proposal

Manual updates are the only implemented behavior. EasyList currently marks the lists with a four-day expiry/update frequency; an optional automatic daily check while the app is idle is a reasonable candidate, but it would make external requests without a button press. This schedule is **not approved or implemented** and requires separate owner approval. No update telemetry would be collected.

## Acceptance and recommendation

| Requirement | Status |
|---|---|
| Three supplied loopback cases | PASS — owner-confirmed, narrowly scoped |
| Update parsing, engine compile, generation cache and local recovery | PASS — automated/source |
| Settings-only permission boundary | PASS — automated/source |
| Actual public-site compatibility, enabled/disabled | INCONCLUSIVE — agent run DNS failure; host comparison PENDING |
| Settings/override/exception interactions and restart persistence | PENDING — native runtime |
| Actual public list download and update action | PENDING — Windows runtime/network |
| Online dependency advisory review | PENDING |
| Same-workload matcher microbenchmark, release mode | PASS — five samples; median p95 8 µs; release guard preserved |
| Debug-mode 10 ms matcher guard | Historical FAIL retained; guard now applies only in optimized builds |
| Multi-view performance, replacement and natural shutdown | PENDING |

**F5.2B recommendation: CONDITIONAL / owner review pending.** The bounded updater implementation and its local validation are ready for review, but the public compatibility run was inconclusive because external names did not resolve in the agent runtime; host compatibility and updater runtime remain unvalidated. An earlier debug-only run exceeded the performance guard, while the same release workload passed in five runs; the guard now applies only to optimized builds. Production WebView2 callback and comparative performance remain unvalidated. The fresh RustSec audit was attempted but blocked by read-only Cargo home locking and DNS failure when pointed at a workspace-local database. Keep both blocking toggles disabled by default. F5.2B is not accepted until runtime, performance, audit and compatibility checks are reviewed. F6 remains unauthorized.
