# Polydeck+ — D5.1C Parser Hardening and DNS Lifecycle Evidence

**Status:** D5.1 remains open pending owner review. **D5.2 recommendation: GO for review only**, based on the spike results below; no D5.2 implementation is started or authorized by this report.
**Baseline:** `1145eea`.
**Scope:** Isolated `spikes/d5_1` crate and controlled fixtures only. The production application dependency graph, user profiles, authentication sessions, workspace configuration, and website behavior are unchanged. D4 live product acceptance remains pending.
**Environment:** Windows 11 x64, Rust/Cargo 1.99.1. Dates in evidence are UTC.

## Decision summary

D5.1C closes the two blockers identified in D5.1B at spike level. The approved direct `quick-xml = "=0.42.0"` dependency adds no package to the resolved graph and enables a streaming XML preflight before feed-rs. Boundary and hostile fixtures reject over-budget input before the feed-rs closure is called. Dedicated release-process probes recorded the elapsed time and Windows memory counters; these observations are not hard resource guarantees.

The in-process `GetAddrInfoExW` route could not promise bounded shutdown after cancellation. The spike now resolves in an individually owned helper process, assigns it to a kill-on-close Windows Job Object, and terminates and waits for that exact child at a four-second resolver deadline. A fixed two-worker/four-queued-refresh pool carries the real HTTP fetch-and-parse path. Tests cover real Windows `localhost` DNS into a test-only local HTTPS fixture, ureq's exact connector address and preserved `feed.test` TLS identity, repeated child timeout/cleanup, queue saturation, queued cancellation, and worker shutdown while resolver children are pending.

The primary controlled HTTPS/HTTP regression matrix remains passing. The current RustSec advisories RUSTSEC-2026-0194 and RUSTSEC-2026-0195 both list quick-xml versions `>=0.41.0` as patched; the exact 0.42.0 pin is outside their affected ranges. The local cached cargo-audit database is older than those advisory entries, so its zero-finding result is not represented as a fresh database update.

**Recommendation:** **D5.2 GO for the owner review gate**, with the helper-process packaging/launch contract and remaining feed compatibility limitations called out below. This is not D5 final acceptance. D4 live Product GO and D6 technical acceptance remain pending. D5.2 must not start without explicit owner approval.

## 1. Dependency confirmation

### Exact pins and metadata

| Package | Spike pin | Metadata and impact |
|---|---|---|
| `feed-rs` | `=3.1.0` | Existing isolated pin. Continues to parse only after preflight. Its normal features already select quick-xml's `encoding` feature. |
| `ureq` | `=3.6.0` | Existing isolated pin; no HTTP/TLS configuration change in this package. |
| `windows-sys` | `=0.61.2` | Existing isolated pin. Added only the Windows binding feature flags used by the helper Job Object and process-memory probe: `Win32_Security`, `Win32_System_JobObjects`, and `Win32_System_ProcessStatus`; existing Winsock, Foundation, IO, and Threading features remain. |
| `quick-xml` | `=0.42.0` | Owner-approved direct dependency in `spikes/d5_1/Cargo.toml` only; `default-features = false`, `features = ["encoding"]`. MIT, `rust-version = 1.86`; compiles with the pinned project toolchain. |

`quick-xml 0.42.0` was already resolved through feed-rs. The lockfile package count remains **119**; the lockfile diff adds only the root package's direct `quick-xml` dependency edge. The expanded feature tree remains `encoding` → `encoding_rs`; quick-xml's `default` feature is empty, and no Tokio/serde/HTML features were added. No production `Cargo.toml` or lockfile changed. The expanded Windows bindings select APIs from existing `windows-sys`; no crate package was added.

The local `cargo audit --no-fetch --stale --file spikes/d5_1/Cargo.lock --json` scanned 119 locked packages and reported zero findings against its cached database. That database reported no last-updated timestamp and did not include the current 2026 quick-xml advisories, so it is not the authoritative basis for this pin. The RustSec advisory pages state that both findings are patched in `quick-xml >=0.41.0`; the pinned 0.42.0 source includes bounded namespace binding accounting and the duplicate-attribute hash prefilter. See [RUSTSEC-2026-0194](https://rustsec.org/advisories/RUSTSEC-2026-0194.html) and [RUSTSEC-2026-0195](https://rustsec.org/advisories/RUSTSEC-2026-0195.html). **Package graph/build:** no additional package and no separate quick-xml compile unit beyond the already-resolved package; the direct dependency exposes the already-enabled parser to this isolated crate. **License:** MIT is compatible with the project's Apache-2.0 license, subject to retaining notices in any future distribution.

## 2. Streaming preflight implementation

`spikes/d5_1/src/xml_preflight.rs` uses quick-xml's `NsReader<DecodingReader<Cursor<_>>>`, matching feed-rs's XML decoding/namespace path and XML 1.0 event normalization. It enables the same empty-element expansion and closing-name trimming options. It validates element and attribute namespace prefixes, rejects ambiguous/unbound prefixes, applies quick-xml's 128 in-scope binding cap to stay within feed-rs's practical namespace behavior, and separately tracks the requested per-element and document-wide namespace declaration caps. Entry count, attribute totals, and cumulative logical field text are checked during the streaming pass. Only after it returns success does `parse_after_preflight` call feed-rs.

The implementation enforces:

| Limit | Cap | Validation |
|---|---:|---|
| Complete XML input | 2 MiB | exact size accepted; one byte over rejected before reader construction |
| Nesting | 64 | exact depth accepted; depth 65 rejected |
| Elements | 50,000 | exact count accepted; 50,001 rejected |
| Attributes/element | 32 | exact count accepted by the boundary fixture; 33 rejected |
| Raw name+value bytes/element | 4 KiB | exact total accepted; one byte over rejected |
| Attribute value | 2 KiB | exact value accepted; oversized values rejected |
| Namespace declarations/element | 16 | exact count accepted; 17 rejected |
| Namespace declarations/document | 1,024 | exact count accepted across sibling scopes; 1,025 rejected |
| RSS/Atom entries | 200 | exact count accepted; 201 rejected |
| Logical title/summary/description/source text | 4 KiB per field | exact size accepted; cumulative overflow across text/CDATA/reference rejected |
| Identifier/URL text | 2 KiB per field | exact size accepted; overflow rejected |
| Individual decoded text event | 64 KiB | exact event accepted; one byte over rejected |
| Aggregate decoded text | 1 MiB | exact fragmented total accepted; one byte over rejected |

Predefined XML entities and numeric character references are counted after decoding. DTDs, custom/unknown entities, invalid XML 1.0 character references, malformed/truncated documents, invalid UTF-8, duplicate attributes, and unbound namespace prefixes are rejected. Text limits are cumulative across fragmented text, CDATA, and reference events; they are not based on a single node. HTML summaries remain omitted and marked unavailable; no HTML parser or renderer was introduced.

The field detector recognizes local element names `title`, `summary`, `description`, `subtitle`, `source`, `id`, `guid`, `link`, and `url`, without assuming an RSS versus Atom namespace. This deliberately conservative rule can reject non-feed XML or an extension element that reuses one of those names. Namespaces with more than 128 simultaneous bindings are rejected by the aligned quick-xml/feed-rs compatibility cap even when the document-wide 1,024 declaration budget is otherwise available. These are explicit compatibility limitations. The preflight validates XML structure and budgets, but does not replace feed-rs semantic parsing.

The test `structural_rejection_happens_before_feed_rs_is_called` injects a parser closure and confirms it is not invoked for a rejected field. This is direct ordering evidence, not inference from a parser error.

### Adversarial and boundary matrix

| Input | Result |
|---|---|
| RSS 2.0 and default/prefixed Atom 1.0; Unicode, namespaces, predefined and numeric references | PASS |
| Input byte cap exact / +1 | PASS / reject |
| Depth 64 / 65 | PASS / reject |
| Elements 50,000 / 50,001 | PASS / reject |
| 32 / 33 attributes; 4 KiB / 4 KiB+1 attribute bytes | PASS / reject |
| Attribute value at 2 KiB / over cap | PASS / reject |
| 16 / 17 declarations on an element; total 1,024 / 1,025 declarations | PASS / reject |
| 200 / 201 item or entry elements | PASS / reject |
| Each logical field at cap / fragmented overflow by one byte | PASS / reject |
| 64 KiB / 64 KiB+1 text event; fragmented 1 MiB / +1 aggregate | PASS / reject |
| DTD, custom entity, entity expansion payload | reject before feed-rs |
| Malformed UTF-8, malformed/truncated XML, duplicate attributes, unresolved prefix | reject before feed-rs |
| Namespace URI amplification close to the 2 MiB input cap | reject before feed-rs; observed resource use recorded below |

`quick-xml` performs synchronous work. No caller-side timeout is claimed to interrupt it. The accepted input, depth, element, attribute, event, namespace, and cumulative text limits provide finite input/work dimensions, while dedicated-process timings are empirical only. They do not constitute a hard CPU scheduling guarantee.

### Parser resource observations

The reproducible release probe is `spikes/d5_1/src/bin/xml_parser_probe.rs`; raw results are in [D5_1C_PARSER_RESOURCE_RESULTS.json](D5_1C_PARSER_RESOURCE_RESULTS.json). Each mode is a separate process. It samples Windows `PROCESS_MEMORY_COUNTERS_EX.PrivateUsage` every 2 ms and records cumulative `PeakWorkingSetSize`. Results: 50 parses of exact-2-MiB valid comment input took 57 ms total (all accepted); 20 near-2-MiB namespace-amplification inputs took 49 ms (all rejected), sampled private commit peak 10,317,824 bytes and peak WS 12,320,768 bytes; 100 parses of 50,001 elements took 1,092 ms (all rejected); 200 parses of 1,048,744-byte fragmented aggregate-text input took 27 ms (all rejected); 1,000 depth-65 attempts took 11 ms; 1,000 DTD attempts took 1 ms.

These observations are measured process memory, not per-parse incremental allocation. `PrivateUsage` is sampled and may miss short-lived peaks; `PeakWorkingSetSize` is the OS process peak working set, not private working set. Parser memory remains theoretically bounded by the 2 MiB source, the largest buffered event, namespace bindings capped by quick-xml, the bounded stack, and finite field/object counts, but no formal allocator upper bound is claimed. The exact-process measurement can be rerun with `cargo run --release --manifest-path spikes/d5_1/Cargo.toml --bin xml_parser_probe -- <mode> <iterations>`.

## 3. DNS lifecycle and integrated refresh worker

### Architecture decision

In-process asynchronous Winsock cancellation remains unsuitable as a final lifecycle boundary: even when cancellation is requested, operation storage must stay valid until completion, and Windows providers are not guaranteed to stop within a caller deadline. The spike therefore uses the authorized third option: a small, spike-only resolver child executable (`src/bin/d5_dns_helper.rs`) and a parent process manager (`src/dns_process.rs`). It does not replace ureq, change the DNS destination policy, or modify application dependencies.

Protocol and ownership:

1. The parent passes only `--resolve HOST PORT` as argv; no cookies, credentials, profile path, feed body, or website storage are sent. Standard input is a one-line `GO` start token: until it arrives, the child remains idle and exits if the parent pipe closes. This closes the spawn-to-Job-Object assignment gap without allowing a DNS operation to begin early. The child writes newline-delimited IP literals to stdout and a nonzero exit for failure. The parent accepts at most 15 addresses, parses them as IP literals, and returns those same socket addresses to ureq's resolver extension. There is no second/fallback lookup in the HTTP transport.
2. Each request owns exactly one child handle. The child is launched without a console window, assigned to a Windows Job Object configured with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, then receives the `GO` token. If Job Object setup/assignment or token delivery fails, the parent kills and waits for that exact child and returns an error. If the parent exits before assignment/token delivery, the child observes closed stdin and exits without starting DNS; after assignment, closing the Job terminates it.
3. The DNS process deadline is at most **4 seconds**, including child startup. On expiry, the parent calls `Child::kill()` only on that owned child, then `Child::wait()` before releasing the Job Object or returning. The Job Object closes any child still attached if the parent unexpectedly exits. No resolver thread is detached and no OS DNS memory pointer is freed from a still-running thread.
4. The application-shaped refresh pool has **2 workers** and a **4-item bounded queue**. Queue-full submissions are rejected, queued work can be cancelled, and shutdown marks queued work cancelled before joining workers. HTTP requests retain the 15-second global refresh deadline; the proposed pool shutdown bound for up to two active network jobs is **20 seconds** (15-second request maximum plus five seconds process/cleanup allowance). The measured pending-resolver integration case shut the pool down in 4.01 seconds, below its five-second resolver-specific assertion.
5. The helper executable must ship adjacent to the consuming executable in the eventual package. This packaging and application-launch contract has not been exercised in the main Tauri bundle. The helper is isolated to this spike; no production build or manifest change points at it.

The default production destination policy still rejects every private, reserved, loopback, link-local, multicast, or mixed public/private answer set. A test-only resolver maps the helper's real Windows `localhost` result to the ephemeral loopback HTTPS fixture port, solely so the end-to-end socket/TLS/worker path can be exercised. That exception exists only in the test module; the production `PinnedPublicResolver` is unchanged and an integration test confirms the configured resolver rejects loopback before connect.

### DNS and worker results

| Check | Result | Evidence |
|---|---|---|
| Real Windows DNS helper resolves `localhost`; child is waited/reaped | PASS | Dedicated integration test, under four seconds |
| Five repeated forced helper deadlines | PASS | Each result includes successful exact-child kill and wait; total under four seconds |
| Two simultaneous pending helper children through the fixed pool; four queued jobs cancelled on shutdown | PASS | Actual child processes, full queue, fifth submission rejected; pool returned in under five seconds (observed 4.01 s) |
| Helper process lifetime cleanup | PASS | `Child::wait()` is required before return; kill-on-close Job Object covers parent exit; no detached resolver thread |
| Actual feed path through bounded pool | PASS | Worker fetched controlled HTTPS RSS, parsed one entry, and delivered result |
| Helper DNS result → ureq TCP connector → controlled HTTPS fixture | PASS | Test-only local mapping; connector recorded exact returned loopback address and fixture port, request host remained `feed.test`, trusted matching TLS certificate succeeded |
| ureq performs no second DNS lookup after pinned resolver result | PASS | Same controlled connector evidence and existing D5.1B no-fallback resolver/connector tests |
| Production resolver blocks local/private answers before connection | PASS | Configured agent with helper resolving `localhost` returned error before connect; private/range tests remain passing |
| Actual stalled OS DNS provider forcibly delayed in a real DNS call | PENDING | System DNS settings were not changed and no external DNS diagnostics were repeated; the process boundary was exercised with a deterministic sleeping child standing in for a blocked provider |
| Application bundle locates and launches helper after packaging | PENDING | Spike build locates Cargo sibling/helper path; Tauri package not changed or exercised |
| Resolver-pinned public host over a real external HTTPS endpoint | PENDING | No public-network diagnostic performed in this package; prior controlled HTTPS pinning/TLS tests remain accepted |

The child process makes operation shutdown demonstrably bounded on the tested Windows host; the deterministic sleeper test validates termination/reaping rather than claiming to induce a specific Windows DNS provider hang. A killed process lets Windows reclaim that process's outstanding resolver resources; the parent retains no pointer into child-owned memory. The package still needs an explicit helper packaging integration check before production adoption.

## 4. HTTPS/HTTP regression and parser summary

All controlled HTTPS integration regressions passed after the resolver/worker changes: resolver-provided socket reached the fixture; origin hostname remained the request/TLS identity; wrong-name and untrusted certs failed; relative/absolute redirects, loops, downgrade, private destinations, mixed answers, environment proxies, slow headers/body, aggregate deadline, chunked overflow, incorrect lengths, compressed response rejection, and cleanup passed. The resolver child was also used on the controlled feed request through the bounded fetch-and-parser worker. No proxy discovery was enabled; automatic decompression remains disabled.

Raw HTML summaries remain explicitly omitted, with an unavailable-summary state. Selection of an HTML-to-text dependency is still a separate D5 product/dependency review item.

## 5. Overall results and remaining criteria

| Criterion | Result |
|---|---|
| Quick-xml exact direct spike pin, feature graph, MIT compatibility, current RustSec status | PASS, with local cargo-audit cache freshness limitation recorded |
| Streaming XML structural preflight and “reject before feed-rs” proof | PASS |
| Specified exact/over boundary and adversarial fixture matrix | PASS |
| Empirical CPU/process memory observation | PASS as observation; no hard execution or allocator bound claimed |
| DTD/custom entity and malformed input rejection | PASS |
| Owned resolver process, kill-on-close ownership, deadline and exact-child reaping | PASS in deterministic Windows helper tests |
| Fixed refresh pool, queue saturation/cancel, actual fetch/parser path, pending-resolver shutdown | PASS |
| Existing controlled ureq socket pinning, HTTPS/TLS/redirect/body/proxy regressions | PASS |
| Stalled system DNS provider under actual OS DNS call | PENDING |
| Main application/bundle helper packaging and process-family validation | PENDING |
| Authenticated feed support | OUT OF SCOPE; HTTPS-only unauthenticated feeds remain planned |
| HTML-to-text conversion | PENDING separate review; HTML remains omitted |
| D4 live product acceptance / Product GO | PENDING, unchanged |
| D6 performance acceptance | PENDING, unchanged |

Latest regression run: **32 spike unit tests passed, 4 spike integration tests passed, and all 12 production application tests passed** (`cargo test --manifest-path spikes/d5_1/Cargo.toml --offline`; root `cargo test --locked --offline`). There is **no demonstrated D5.1C FAIL**. PENDING items are listed above and are not counted as passes.

### Recommendation

**D5.2 GO for owner review only.** The parser structural bypass and unbounded in-process DNS teardown blockers are resolved in the isolated spike, and the bounded process approach is exercised with actual worker fetches and a controlled local HTTPS connection while preserving strict production address checks. The remaining actual stalled-provider and packaged-helper checks are environment/package integration checks, not demonstrated architecture failures. Do not merge spike dependencies into the production app or start D5.2 without explicit owner approval. If review rejects shipping a helper executable beside the application or requires proof under a real stalled system DNS provider, retain D5.1 open and issue NO-GO until that review item is resolved.
