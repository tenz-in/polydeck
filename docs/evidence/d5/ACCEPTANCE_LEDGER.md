# D5 Acceptance Ledger

**Updated:** 2026-12-06
**Gate:** D5 implementation review. D5.1 was conditionally accepted by the owner for the compact D5 package; D5.2 and D5.3 code integration is complete, with runtime acceptance recorded below.

D4 live product acceptance remains **PENDING**. This ledger does not claim Product GO. See [D5 acceptance report](D5_ACCEPTANCE_REPORT.md) for evidence and limitations.

| ID | Acceptance criterion | Status | Evidence / disposition |
|---|---|---|---|
| D5-01 | Approved exact feed-rs, ureq, quick-xml and windows-sys pins are reused | PASS | Isolated spike pins remain exact. Root app now links the spike library; `cargo tree` shows the four direct spike dependencies. `url` advanced from 2.5.7 to 2.5.9 because feed-rs 3.1.0 requires `url ^2.5.8`; no other existing direct pin changed. |
| D5-02 | HTTPS-only fetching, direct connections, destination validation, DNS pinning, TLS verification, bounded response and XML preflight | PASS in regression suite | D5.1C's 32 unit and 4 HTTPS/process integration tests pass again; no security policy was weakened. Live public feed access remains untested. |
| D5-03 | Bundled DNS helper can launch and exit under the application executable | PASS for executable protocol smoke; integrated worker path PENDING | Release `polydeck-plus.exe --resolve localhost 443` with the helper token returned `::1` and `127.0.0.1`, exit 0, child exited. Actual refresh through a feed request in the UI remains pending. Packaged installer verification is deferred to D6. |
| D5-04 | Add Column supports RSS/Atom with editable HTTPS URL/title and existing themes | PASS in implementation; live UI PENDING | Added form and state integration; real UI smoke was interrupted by a Windows Security prompt after a launch without disposable arguments. Do not count that launch as acceptance evidence. |
| D5-05 | RSS columns coexist with workspaces, widths, ordering, duplication and focus mode | PASS in state/layout integration; runtime regression PENDING | Column kind and refresh preference are versioned in workspace JSON; v1 migration and validation tests pass. RSS reader/article labels are passed through the existing geometry boundary. |
| D5-06 | Feed rows display title/date/source/safe plain text; raw HTML is omitted | PASS in code and cache tests; native render PENDING | Reader uses DOM `textContent`, bounded DTO, and explicit “HTML summary omitted” state. No HTML conversion dependency or remote images were added. |
| D5-07 | Manual refresh uses the bounded worker pool; auto-refresh is 30 minutes or Off and active-workspace-only | PASS in implementation; live fetch PENDING | Queue/pool behavior is covered by the re-run D5.1C tests. End-to-end native UI fetch remains PENDING. |
| D5-08 | Local bounded cache and stale-data fallback; no auth data stored | PASS in cache tests | Versioned per-feed JSON cache is outside the repository under `%LOCALAPPDATA%`; 200-entry, 5 MiB/feed, 25 MiB aggregate caps and safe atomic replacement are implemented. Cache round-trip test verifies credential-like fields are absent. |
| D5-09 | Article navigation uses a separate unprivileged WebView, isolated from reader DTO and shell commands | PENDING runtime isolation | Separate lazy article view, separate data directory/profile, denied popup/permissions, and HTTPS-only route checks are implemented. Reader generation route checks have unit coverage. Native reader-to-article-to-reader runtime validation and profile-lock cleanup are not yet demonstrated. |
| D5-10 | Dynamic helper, reader/article profile and normal shutdown cleanup | PENDING | Basic helper subprocess exits and is reaped. Full app refresh-worker shutdown and temporary article-profile cleanup after WebView2 lock release need D6 host validation. |
| D5-11 | App regression tests and release build pass | PASS | `cargo fmt --all -- --check`; root `cargo test --locked --offline` (16 tests); spike suite (32 unit + 4 integration); and release build passed. |
| D5-12 | Privacy-safe RSS reader screenshots | PENDING | A synthetic local-feed UI capture is still needed after the isolated test window can be opened without the Windows Security prompt. |
| D4-PRODUCT | Bluesky and Reddit live product workflows and session acceptance | PENDING | Owner-deferred manual acceptance remains unchanged; Product GO is not claimed. |
| D6-TECH | Fresh advisory audit, packaged helper, startup/memory/CPU thresholds and Edge comparison | PENDING | Mandatory before full Technical GO. |

## Decision at this gate

**D5 implementation review: CONDITIONAL / RUNTIME ACCEPTANCE PENDING.** Regression tests and release build pass, but do not enable RSS for ordinary use until the bounded refresh path is proven in the packaged app and the separate reader/article navigation and restoration boundary passes a real runtime check. Do not interpret source-level implementation or unit tests as those runtime passes. Remaining D6 items and D4 Product acceptance remain separate.
