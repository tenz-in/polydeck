# F5.2A — Production Adblock Engine and Filter-List Integration

**Baseline:** `db10c61`
**Review state:** owner loopback test accepted; broader F5.2B compatibility review pending
**Product status:** opt-in only; not a release acceptance or Product GO

## Summary

This package integrates network-only filtering into the Windows WebView2 path, keeps the setting off by default, reuses two pinned list snapshots, and exposes global, per-column, and exact-origin controls. The dependency and list notices are included with the application source. Automated matcher, persistence, capability, and release-build checks pass. The owner later completed the controlled production `WebResourceRequested` loopback test at baseline `2f257c5`; this owner result supersedes the earlier agent-host limitation for that narrowly scoped runtime criterion. No real website or authenticated profile was used for that loopback result.

This remains a review build, not release approval. The owner supplied the following successful result for the controlled production WebView2 loopback fixture:

```json
{"ad":false,"tracker":false,"allowed":true}
{"/fixture.html":1,"/assets/allowed.js":1,"/favicon.ico":1,"/counts":46}
```

The two blocked script requests did not reach the fixture server. This establishes only the named synthetic ad/tracker cases and legitimate-resource allowance; it does not establish general real-site filtering effectiveness.

## Dependency and licensing review

The reviewed current crate release is `adblock` 0.13.6 (2026-11-17), pinned exactly with default features disabled. The upstream crate uses edition 2024 and declares MPL-2.0; its manifest does not declare `rust-version`. Edition 2024 makes Rust 1.85 the minimum edition toolchain; the repository build was made with rustc 1.99.1. The upstream release notes and source are linked below. Only `embedded-domain-resolver` and `full-regex-handling` are enabled; `embedded-domain-resolver` pulls the `addr` feature. The parser is configured for `RuleTypes::NetworkOnly`, and `FilterSet::new(false)` avoids retaining original text entries. Cosmetic filters and debug rule details are excluded.

| Dependency | Exact version | License | Change |
|---|---:|---|---|
| `adblock` | 0.13.6 | MPL-2.0 | New runtime dependency; 2024 edition |
| `addr` | 0.15.6 | MIT OR Apache-2.0 | New transitive package; embedded resolver feature |
| `arrayvec` | 0.7.9 | MIT OR Apache-2.0 | New transitive package |
| `either` | 1.19.0 | MIT OR Apache-2.0 | New transitive package |
| `flatbuffers` | 25.12.19 | Apache-2.0 | New transitive package |
| `itertools` | 0.14.0 | MIT OR Apache-2.0 | New transitive package |
| `psl` | 2.1.274 | MIT OR Apache-2.0 | New transitive package |
| `psl-types` | 2.0.11 | MIT OR Apache-2.0 | New transitive package |
| `seahash` | 4.1.0 | MIT | New transitive package |

The lockfile contains 446 package entries versus 437 at the baseline (+9: the engine and eight supporting packages). `sha2` 0.11.3, `windows` 0.62.2 and `windows-sys` 0.61.2 were already in the lockfile through existing spike/application resolution; SHA-256 and WebView2 COM features add no further package entries. The `windows-sys` feature set adds `Win32_System_ProcessStatus` for the benchmark test only. Feature-tree review showed no cosmetic feature enabled.

[`THIRD_PARTY_NOTICES.md`](../../../THIRD_PARTY_NOTICES.md) includes the adblock-rust notice and [`resources/licenses/MPL-2.0.txt`](../../../resources/licenses/MPL-2.0.txt) carries its upstream license text. EasyList and EasyPrivacy are separate list-data works. Their upstream licensing is GPL-3.0-or-later or CC BY-SA 3.0-or-later; this repository relies on CC BY-SA 3.0 for the two unmodified snapshots and includes attribution/provenance in [`resources/filter_lists/NOTICE.md`](../../../resources/filter_lists/NOTICE.md).

### Pinned list snapshots

Both snapshots came from the official EasyList service and identify upstream commit `52f28469625ce6378005af595cd8afbecfbd0b56`, version `202612080935`, last modified 2026-12-08 09:35 UTC. Current files are data, not executable code. Each is hash-checked before parsing at startup when filtering is enabled. The SHA-256 check proves local byte identity with the reviewed copy; it does not establish publisher authenticity. Online updates are not implemented.

| List | Bytes | SHA-256 |
|---|---:|---|
| EasyList | 2,145,147 | `00978917cf730f4a3051ff919df06d1b159e3732df7c31480811e79d17f12dc1` |
| EasyPrivacy | 1,527,917 | `0e7de6c69640549a1740c7185351f69ff12e24a0fdbf4a6a992585297beedb3b` |

Snapshots are embedded as separate list data under `resources/filter_lists/`; each has a 4 MiB individual ceiling. No downloader or updater is present.

## Architecture and security boundary

- One `OnceLock<Arc<FilterRuntime>>` shares two compiled `Engine`s across website WebViews. One engine contains the EasyList rules and the other EasyPrivacy rules.
- Rules are loaded and compiled outside the COM request callback. Initialization occurs only if a global setting or an enabled per-column override requires the engine. Default-off startup incurs no filter compilation.
- A native WebView2 adapter in `native_views.rs` starts external WebViews at a one-shot bundled bootstrap route, installs `WebResourceRequested` on the controller, and only then navigates the view to the requested external URL. If registration fails, creation fails closed for that view; it does not navigate without the filter hook.
- The handler reads the request URI, method, WebView2 resource context, and controller's current top-level source URL. It does not read headers, cookies, request bodies, response bodies, or page content, and never logs or persists URLs. Unknown resource types, invalid URLs, shell-origin URLs, missing engine/context, and disabled policies fail open.
- For a match, the adapter supplies a fixed empty HTTP 204 response. It does not construct a response from rule data. The event/filter registration is removed when the native view closes.
- Shell-only Tauri commands configure per-column policy and exact-origin exceptions. Settings-dialog-only commands configure global preferences and read aggregate in-memory counters. The remote website views receive no new Tauri commands or capabilities. `tests/web/command-capabilities.test.cjs` verifies exact command permission assignment.
- Origin exceptions are canonical HTTP(S) origins only, with no userinfo, path, query, or fragment, and are bounded at 256. Changing per-column policy or adding an exception reloads only that column so already-blocked resources can be retried. Settings explain that new requests are affected and that reload may be needed.
- Counters contain only totals and cumulative/maximum matcher nanoseconds in process memory. They contain no host, URL, rule text, or per-request record.

The intercepted event is synchronous on the WebView2 UI thread. The callback performs URL/context validation, takes short in-memory locks and evaluates the shared matcher. It does no filesystem, list parsing, networking, or asynchronous waiting. Microsoft documents that requests can remain blocked until the handler returns and that the event is raised on the WebView2 UI thread; keep the callback latency measurement and real-page responsiveness checks as release gates.

## Validation results

### Automated and build results

| Check | Result | Evidence |
|---|---|---|
| Pinned list hash, version, commit and title validation | PASS | Unit tests reject a byte-modified snapshot |
| EasyList ad-rule match and EasyPrivacy tracker-rule match | PASS | Synthetic `ad.js` and `analytics.js` match tests |
| Global enabled/disabled, per-column enabled/disabled, exact-origin exception, unknown-context fail-open | PASS | Rust unit tests |
| Workspace v4-to-v5 migration and filtering settings validation | PASS | Application unit tests |
| Command registration/capability audit | PASS | Node permission regression suite, 12/12 |
| Application unit suite | PASS | `cargo test --offline --bin polydeck-plus`, 48/48 |
| Release review build | PASS | [`target/f5_2a_build/release/polydeck-plus.exe`](../../../target/f5_2a_build/release/polydeck-plus.exe); `cargo build --release --offline --target-dir target/f5_2a_build --bin polydeck-plus` |
| Formatting | PASS | `cargo fmt --all -- --check` |
| Current dependency audit | PENDING | Offline `cargo audit --no-fetch` read 1,617 locally cached advisories; it reported only existing `chrono 0.4.45` unmaintained advisory RUSTSEC-2026-0543, no `adblock` finding. The database could not be refreshed and crates.io index lock access warned; this is not a current online audit. |

### Matcher microbenchmark

Release-mode test-process sample, not a WebView2 end-to-end or product acceptance benchmark:

- Both engines built in 88 ms.
- 2,048/2,048 synthetic requests blocked as expected.
- Matcher p50 7 μs; p95 7 μs; maximum 997 μs for this single sample.
- About 125,003 synthetic decisions/s.
- Test process deltas during engine construction: 9,568,256 bytes working set and 5,226,496 bytes `PrivateUsage`/private commit. These are process deltas, not engine-only attribution or private working set.
- This timing excludes WebView2 COM dispatch and page/rendering overhead; one observed maximum is not a stable latency distribution.

The default-off path and full application startup cost with filtering disabled versus enabled remain **PENDING**. Four/eight live WebView overhead, sustained CPU, process-family shutdown and ordinary website responsiveness remain **PENDING**.

### Production WebView2 loopback integration — owner-executed

**PASS — limited to the controlled fixture.** Owner-reported result at baseline `2f257c5`: the page reported `{"ad":false,"tracker":false,"allowed":true}`. Server counts were `{"/fixture.html":1,"/assets/allowed.js":1,"/favicon.ico":1,"/counts":46}`; neither blocked script arrived. The legitimate script was served. The agent's earlier listener timeout is retained as historical environment evidence but is no longer a blocker for these exact cases.

This is not evidence of broad site compatibility, absence of false positives, or a particular percentage of blocked ads/trackers on public websites. Those checks are assigned to [F5.2B](F5_2B_COMPATIBILITY_AND_UPDATES.md).

## Reproducible Windows host procedure

From repository root, in a first PowerShell window start the controlled server:

```powershell
.\scripts\f5_2a_loopback_fixture.ps1 -Port 49173
```

In a second PowerShell window launch the app with a fresh config/profile and both lists enabled:

```powershell
.\scripts\run_f5_2a_loopback_review.ps1 -Port 49173
```

The page should show `ad:false`, `tracker:false`, `allowed:true`; the loopback `/counts` response should increase for `/fixture.html`, `/assets/allowed.js`, and `/counts`, but not for `/common/ad.js` or `/analytics/analytics.js`. This host-side result is not yet recorded. Close Polydeck+ normally, then press Ctrl+C in the fixture server window. The review root is printed by the launcher and remains under ignored `target/f5_2a_review/run-*`; do not use personal profiles. `LOCALAPPDATA` is unchanged.

## Acceptance status

| Requirement | Status |
|---|---|
| Engine dependency pin, feature selection and license notice | PASS — source/lock review |
| Filter-list provenance, snapshot metadata, hashes and attribution | PASS — source/data review; upstream hash is not treated as signature |
| Default-off configuration and v4 migration | PASS — automated/source |
| Shell/settings-only commands and no remote capabilities | PASS — automated permission audit |
| Shared in-memory matchers and network-only rules | PASS — unit tests/source |
| Safe fixed block response, pre-navigation registration and cleanup | PASS — implementation review; Windows runtime path pending |
| Global settings and per-column UI rendering | PARTIAL — code built; Add Column owner dialog rendered; no runtime interaction proof for filtering controls |
| Production interception blocks the two synthetic ad/tracker requests and allows the legitimate loopback resource | PASS — owner-executed; exact result and counts recorded above |
| Disable/exception/redirect/resource-type behavior through actual WebView2 callback | PENDING — matcher unit tests pass; full callback integration not observed |
| 4/8 WebView latency, memory/CPU, startup impact, shutdown and normal-site compatibility | PENDING |
| Fresh online RustSec advisory audit | PENDING |
| Owner review of the controlled F5.2A loopback case | PASS — owner confirmed at baseline `2f257c5`; broader compatibility and release acceptance remain pending |

## Recommendation

**F5.2A scoped loopback gate: PASS.** The owner validated the production request interception for the two synthetic list matches and one allowed resource. F5 as a whole remains in progress: UI control persistence, public-site compatibility, online advisory refresh, update transport, performance and lifecycle are not inferred from this controlled result. Blocking remains disabled by default.

## References

- [WebView2 custom management of network requests](https://learn.microsoft.com/en-us/microsoft-edge/webview2/how-to/webresourcerequested)
- [WebView2 `WebResourceRequested` event](https://learn.microsoft.com/en-us/dotnet/api/microsoft.web.webview2.core.corewebview2.webresourcerequested)
- [adblock-rust 0.13.6 release notes](https://github.com/brave/adblock-rust/blob/master/CHANGELOG.md)
- [adblock-rust upstream license](https://github.com/brave/adblock-rust/blob/master/LICENSE)
- [EasyList licensing](https://easylist.to/pages/licence.html)
- [Official EasyList repository](https://github.com/easylist/easylist)
