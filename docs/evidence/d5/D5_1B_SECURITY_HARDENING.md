# Polydeck+ — D5.1B Security Hardening Evidence

**Status:** D5.1 remains open. D5.2 recommendation: **NO-GO**.
**Baseline:** `eb12c8b` (reviewed D5.1 NO-GO).
**Scope:** Isolated network/parser spike only. No production dependency, profile, workspace, or website behavior changes.
**Environment:** Windows 11 Home 25H2, Rust/Cargo 1.99.1.

This report supplements, rather than replaces, the historical [D5.1 technical spike](D5_1_TECHNICAL_SPIKE.md). The D4 live Product GO requirements remain pending and unchanged.

## Decision summary

The ureq connection boundary passed controlled local HTTPS checks: the socket connector received the exact address from the test resolver, the request reached that loopback fixture, the original hostname was retained for TLS hostname verification, and incorrect hostnames/untrusted certificates failed. Redirect, HTTP framing, size, timeout, compression, and proxy-environment cases passed.

The DNS helper no longer creates detached resolver threads. It uses Windows `GetAddrInfoExW` with an overlapped completion event, requests cancellation at the timeout, and retains operation resources until completion. A fixed worker pool and bounded queue cap active/queued operations. However, Microsoft documents that some synchronous name-service providers may continue after `GetAddrInfoExCancel`; the current safe-resource path waits indefinitely for completion. Actual timeout/cancellation and shutdown while an OS DNS request is pending are therefore **PENDING**, and bounded shutdown duration is a **FAIL** against the requirement. The parser still lacks pre-parse structural limits; direct `quick-xml` use awaits owner approval. Both gaps block D5.2.

## Dependency and security audit

The isolated spike has three direct dependencies:

| Crate | Pin | Scope | Notes |
|---|---:|---|---|
| `feed-rs` | `=3.1.0` | Isolated D5.1 crate | RSS/Atom parser; `quick-xml 0.42.0` remains transitive. |
| `ureq` | `=3.6.0` | Isolated D5.1 crate | `default-features = false`, `native-tls`; cookies, gzip, SOCKS, automatic JSON and charset conversion are absent. |
| `windows-sys` | `=0.61.2` | MIT OR Apache-2.0; Rust 1.71 | Isolated D5.1 crate only. Adds the existing pinned Windows bindings needed by the resolver spike; features: `Win32_Foundation`, `Win32_Networking_WinSock`, `Win32_System_IO`, `Win32_System_Threading`. |

The production manifest and lockfile are unchanged. The isolated feature tree is saved in [`cargo-tree-features-d5_1b.txt`](cargo-tree-features-d5_1b.txt); the lockfile scan covers 119 crate packages and the active host normal dependency tree contains 97 unique packages. The production test suite remains unchanged.

The Windows resolver uses `GetAddrInfoExW`, `GetAddrInfoExCancel`, and `GetAddrInfoExOverlappedResult`, with an event from the standard Windows threading APIs. Microsoft describes cancellation as asynchronous and notes that legacy/synchronous name-service providers can continue running after cancellation. The event and result storage must remain alive until completion. See [GetAddrInfoExW](https://learn.microsoft.com/en-us/windows/win32/api/ws2tcpip/nf-ws2tcpip-getaddrinfoexw) and [GetAddrInfoExCancel](https://learn.microsoft.com/en-us/windows/win32/api/ws2tcpip/nf-ws2tcpip-getaddrinfoexcancel).

`cargo audit` read a local copy of the previously refreshed advisory database because its default database lock is on a read-only host path. It scanned the exact isolated lockfile and exited successfully with no advisory findings reported. The database copy operation did not change the system advisory database. This audit is tied to the 2026-12-06 snapshot; rerun on future lock changes.

Direct use of `quick-xml` is not implemented. It is already present transitively at `0.42.0`; adding it to the isolated manifest is awaiting explicit owner approval, as required by the D5.1B authorization. No dependency was added to production.

## DNS lifecycle implementation and evidence

`spikes/d5_1/src/windows_dns.rs` replaces the ureq default resolver's timed detached helper behavior:

1. A worker calls `GetAddrInfoExW` with a `OVERLAPPED` object and manual-reset event.
2. On the resolver deadline it requests `GetAddrInfoExCancel`.
3. It waits for the completion event, reads the operation status, then frees the address list and event. It does not free memory still owned by an outstanding Windows operation.
4. The resolver itself is synchronous from its caller's perspective and creates no thread. `BoundedWorkers` is the intended invocation boundary for refresh requests; its queue is a bounded `sync_channel` and saturation rejects work rather than creating another thread.

| Check | Result | Evidence |
|---|---|---|
| No resolver helper thread per request | **PASS — implementation review** | Windows API async operation runs on the fixed worker; no spawn-per-DNS helper. |
| Repeated local resolver calls | **PASS — limited** | Ten `localhost` resolutions completed with loopback results under the per-call 3 s assertion. No public DNS diagnostic was made. |
| Worker concurrency and queue bound | **PASS — component tests; integration PENDING** | One/two-worker cases cap active jobs; a full one-slot queue rejects another submission. The non-UI harness does not yet wire all fetch calls through this pool, so end-to-end concurrent refresh attribution remains pending D5.1 closure. |
| Worker shutdown with queued work | **PASS — synthetic worker test** | Drop joins after bounded queued work is released; test completes within 2 s. |
| Actual Windows DNS timeout/cancellation | **PENDING** | No controlled pending OS resolver query was induced. The ten localhost checks complete immediately and do not exercise cancellation. |
| Shutdown while an OS provider remains pending | **FAIL — bounded duration not established** | The safe implementation waits for completion after cancellation. Microsoft documents that some synchronous providers can keep running after a cancellation request. The worker count is capped, but shutdown latency is not. |

`GetAddrInfoExW` is the selected resolver because it returns the Windows host-resolution result set without detached Rust threads and lets the code pass validated socket addresses to ureq. The address policy rejects an empty, oversized, mixed public/private, or special-purpose answer set. The worker pool is tested as a component but is not yet the end-to-end refresh scheduler. A later `DnsQueryEx`/`DnsCancelQuery` prototype could be evaluated against a local custom DNS server, but its callback and result storage must also remain alive until completion; no claim of bounded cancellation is made for it. WinHTTP is not selected yet: connection pinning itself passed, so the approved fallback trigger has not occurred. A different DNS lifecycle mechanism and integrated bounded worker path are required for full D5.1 GO.

## Controlled HTTPS and HTTP integration matrix

The test-only server is `spikes/d5_1/fixtures/https_server.cs`. Each test compiles and starts it as a disposable child executable, binds only to loopback on an ephemeral port, creates a short-lived test certificate, and removes its temporary directory after normal child shutdown. The private key cleanup and temp-directory removal have a dedicated passing test. No PowerShell execution policy was changed; the first `.ps1` fixture attempt was blocked by the host policy and was replaced with the C# executable harness.

The test agent uses a test-only resolver that maps `feed.test` to the fixture's loopback address and permits an ephemeral port only inside test helper calls. Production parsing still requires HTTPS on the default port and production address policy rejects loopback. The test certificate is trusted only by that in-process test agent; no machine/user trust root is installed.

| Test | Result | Evidence / limit |
|---|---|---|
| Valid HTTPS response through exact resolver-provided socket | **PASS** | One resolver call, connector recorded the same loopback socket, fixture recorded the request, and HTTP `Host` retained `feed.test:<port>`. If ureq performed an independent hostname lookup, the local-only `feed.test` fixture would not be reached. |
| Original TLS hostname validation | **PASS — hostname behavior** | Matching `feed.test` certificate succeeds; request to `wrong.test` at the same test socket fails. SNI bytes are not separately captured. |
| Untrusted certificate rejection | **PASS** | Same fixture certificate fails when the test agent uses Windows platform roots only. |
| Redirect destination revalidation | **PASS** | Each accepted relative, query-only, and absolute HTTPS redirect causes another resolver call. Connector records remain the validated fixture address. |
| Relative and absolute redirect handling | **PASS** | `../ok`, `?next=1`, and absolute HTTPS target reach expected fixture route. |
| Redirect loop and maximum count | **PASS** | Loop is rejected at the configured five-hop cap. |
| HTTPS downgrade and private redirect target | **PASS** | `https`→`http` and redirect to `127.0.0.1` are rejected before following. |
| Direct-only proxy behavior | **PASS — environment test** | Agent `.proxy(None)`, with no `win-system-proxy` feature, succeeds in a child process whose upper/lowercase HTTP(S)/ALL proxy variables point to a dead loopback port. No Windows proxy setting was inspected or modified. |
| Private/reserved destination and mixed DNS answers | **PASS — policy unit tests** | Tests cover RFC1918, loopback, shared, link-local, documentation, special-use IPv4/IPv6 and mixed answer sets. IANA special-purpose ranges use the 2025-10-09 registry snapshot ([IPv4](https://www.iana.org/assignments/iana-ipv4-special-registry), [IPv6](https://www.iana.org/assignments/iana-ipv6-special-registry)); this is a policy test, not a live external DNS test. |
| Slow headers, slow body, and aggregate deadline across redirects | **PASS — local fixture** | 200 ms and 300 ms caller deadlines reject delayed responses; two 150 ms redirect responses share a 250 ms total budget. Each returns under 1 s. |
| Chunked oversized body | **PASS** | A chunked response larger than 2 MiB is rejected during bounded streaming. |
| Incorrect Content-Length | **PASS — observed framing behavior** | Declared 100/actual 5 fails as a short body; declared 5/actual 10 returns only the declared 5 bytes. |
| Compression | **PASS** | `Content-Encoding: gzip` is rejected; the request explicitly asks for identity and no decompressor feature is enabled. |
| Fixture process/key/temp cleanup | **PASS** | Test sends a normal stop signal, asserts zero exit, verifies generated test key cleanup, and verifies the temp directory is absent. |
| Production public endpoint connectivity | **NOT RUN** | No public feed or external diagnostic was used; production resolver was not pointed at the test-only private fixture. |

The successful HTTPS tests validate ureq's exact-address connector path and TLS hostname behavior on this controlled fixture. They do not validate arbitrary public DNS responses, external feeds, live provider behavior, system proxy configuration behavior on every Windows policy setup, or the resolver cancellation issue above.

## Parser structural limits and summaries

| Requirement | Result | Evidence / remaining work |
|---|---|---|
| RSS 2.0 and Atom 1.0 basics; Unicode and stable IDs | **PASS — existing limited fixtures** | Preserved from D5.1; 21-test suite passes. |
| Total response/input bytes ≤2 MiB | **PASS** | Fetch body and parser entry point reject over-cap input. |
| Entry count enforced while processing | **PENDING** | feed-rs constructs the full parsed feed before this harness truncates DTOs to 200 entries. Post-parse truncation is not a structural bound. |
| XML nesting depth and element count | **PENDING** | No streaming preflight exists. |
| Attribute count/size and namespace declaration count/size | **PENDING** | No streaming preflight exists. |
| DTD/entity declarations and expansion attacks | **PENDING** | Existing small internal-DTD behavior is not a complete denial or adversarial corpus. No structural PASS is claimed. |
| Individual text-field limits and normalization | **PENDING** | Existing safe HTML omission is present; per-field caps and pre-parser resource limits are not complete. |
| Parser CPU/memory observations and cancellation | **PENDING** | No adversarial bounded parser experiment exists. A caller timeout is not claimed to terminate synchronous feed-rs parsing. |
| HTML summaries | **PASS — intentionally unavailable** | Plain text is retained; HTML summary data is omitted and marked unavailable. Raw feed HTML is never rendered. |

Recommended next step after approval: add exact `quick-xml = "=0.42.0"` only to the isolated spike; stream events into reusable bounded buffers; reject DTD/general entity declarations; enforce byte, depth, element, attribute, namespace, entry, field and text limits before invoking feed-rs; test adversarial fixtures and measure time/process memory. If the preflight cannot provide a clear structural bound, review replacing feed-rs rather than relying on a caller-side timeout. No HTML-to-text dependency is proposed here. HTML summaries remain unavailable, a known product limitation because many RSS descriptions use HTML; a maintained converter is a separate dependency/product approval item.

For the approved implementation review, proposed structural caps are: 2 MiB total input; depth 64; 50,000 total elements; 32 attributes per element; 4 KiB total attribute bytes per element and 2 KiB per attribute value; 16 namespace declarations per element and 1,024 total; stop when processing would exceed 200 feed entries; 4 KiB logical summary/title/source text and 2 KiB identifiers/URLs. Reject DTDs and entity declarations. Retain a 64 KiB maximum individual text event and 1 MiB aggregate decoded text budget as parser-work guards. These are proposed test limits, not enforced behavior. CPU/memory acceptance should record elapsed parsing time and peak process private working set in a dedicated process; synchronous parser work is not described as cancellable.

## Reader/article isolation refinement for D5.2

- Keep shell, reader, and article as distinct WebView labels. Only the local `shell` label receives the existing privileged capability.
- Accept reader DTO delivery only while navigation state matches the exact bundled reader URL and current per-document generation. Navigation start invalidates pending DTOs; the article view never receives DTOs or reader-specific code.
- Create the article view lazily, on first open, in its own no-capability WebView with isolated temporary storage. Do not share it with Bluesky, Reddit, generic website profiles, other article columns, or the reader surface.
- Bound it to one article view per RSS column and at most four in the active workspace. Destroy inactive workspace article views. Back hides the article view and restores the still-live reader without a reload.
- Feed refresh updates Rust/cache state only while an article is active; it never replaces the current article. Both surfaces use the same Rust-computed column rectangle and only one is shown at a time.
- Delete article profile storage only after the WebView is destroyed, its WebView2 process family exits and profile locks release. If that cannot be verified, retain the temp directory for a later cleanup pass. D5.2 must prove this sequence before shipping; D5.3 will measure the extra view/profile memory and creation cost.

These remain design requirements, not implemented or runtime-validated behavior.

## Regression and reproducibility

| Check | Result |
|---|---|
| `cargo test --manifest-path spikes/d5_1/Cargo.toml` | **PASS — 21 passed, 0 failed**, plus 0 doc-tests; final full run 2.45 s after compile. |
| `cargo test --locked` at repository root | **PASS — 12 passed, 0 failed**, plus utility targets with 0 tests. |
| Production dependency graph | **PASS — unchanged**; only the isolated spike manifest/lock changed. |
| `cargo audit` on copied refreshed advisory DB | **PASS — exit 0, 119 crates scanned, no advisory findings reported**. Default database path was read-only, so the audit used a temp copy; no global policy or database changed. |
| Parser adversarial/resource suite | **PENDING** |
| OS resolver timeout/cancel/shutdown test | **PENDING** |

Reproduce on Windows 11 with the project's Rust toolchain:

```powershell
cargo test --locked --manifest-path spikes/d5_1/Cargo.toml
cargo test --locked
cargo tree --locked --manifest-path spikes/d5_1/Cargo.toml -e features
cargo audit --file spikes/d5_1/Cargo.lock
```

The last command may require an advisory database path writable by the current execution environment. No command changes DNS, proxy, trust roots, or Windows security policy.

## Acceptance ledger and exit recommendation

| Gate | Result |
|---|---|
| Isolated dependency pins and Windows build | **PASS** |
| Existing application and spike regression suites | **PASS — 12 app / 21 spike tests** |
| Exact connected socket from resolver output; no second test DNS lookup | **PASS — controlled fixture** |
| Original host certificate validation; wrong hostname/untrusted certificate rejection | **PASS — controlled fixture** |
| Redirect, timeout, framing, size, compression and proxy-environment integration matrix | **PASS — controlled fixture** |
| Private/reserved and mixed-answer destination policy | **PASS — unit policy** |
| No detached DNS helper threads and bounded worker/queue counts | **PASS — implementation review + worker tests** |
| Effective resolver cancellation and safe bounded shutdown while OS DNS is pending | **FAIL / PENDING — blocking** |
| Parser structure limits and adversarial CPU/memory bound | **PENDING — blocking; direct quick-xml approval required** |
| Feed-rs compatibility after structural preflight | **PENDING** |
| HTML-to-text conversion | **PENDING separate dependency/product review; HTML omitted** |
| D4 live product acceptance / Product GO | **PENDING; unchanged** |
| D5.2 authorization | **NO-GO; not authorized** |

**Recommendation: D5.1B NO-GO for D5.2.** The HTTPS connection boundary is substantially validated and ureq has not demonstrated a need for the WinHTTP fallback. D5.1 cannot close until a DNS lifecycle design proves pending-operation shutdown is safe and bounded, and XML structural preflight is implemented with approved direct access and adversarial resource evidence. No production dependency graph change or D5.2 implementation is authorized by this result.
