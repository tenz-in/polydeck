# D5 Acceptance Ledger

**Updated:** 2026-12-06
**Gate:** D5.1C technical review. D5.2 remains unauthorized pending explicit approval.

This ledger separates demonstrated spike capabilities from acceptance of the future RSS product. D5.1C results do not constitute D5 final acceptance, D4 Product GO, or Phase D Product GO.

| ID | Acceptance criterion | Status | Evidence / disposition |
|---|---|---|---|
| D5.1-01 | Exact dependency pins, feature tree, license compatibility, package graph, and advisory status documented | PASS with freshness note | D5.1C report: quick-xml 0.42.0 is direct only in isolated spike; lock remains 119 packages; MIT; current RustSec entries patched in >=0.41.0. Local cached audit DB was stale. |
| D5.1-02 | Structural preflight rejects over-budget XML before feed-rs | PASS | Limit matrix, exact/+1 fixtures, namespace/encoding/entity/malformed cases, and injected parser-closure ordering test in D5.1C report. |
| D5.1-03 | Adversarial parser elapsed time and process memory measured in dedicated process | PASS as empirical evidence | `D5_1C_PARSER_RESOURCE_RESULTS.json`; sample observations are not hard execution/memory guarantees. |
| D5.1-04 | HTTPS-only fetch, address pinning, TLS identity, redirects, response bounds, direct-only transport and certificate rejection | PASS | Preserved D5.1B HTTPS/HTTP evidence and rerun regressions; D5.1C also exercised helper result through local test TLS fixture to ureq connector. Public external endpoint remains untested. |
| D5.1-05 | Resolver operations and refresh queue are bounded; pending resolver shutdown has a measurable deadline | PASS in spike; packaged app pending | Two workers, four queue slots, four-second helper deadline, kill-on-close Job Object, exact-child wait; repeated timeout and pending-child shutdown tests pass. Tauri-bundle helper launch remains pending. |
| D5.1-06 | Genuine hung Windows DNS provider behavior | PENDING | No system DNS configuration changes or public diagnostics. Deterministic sleeper child verified process termination/reap; real OS provider stall was not induced. |
| D5.1-07 | Main app packaging and process-family cleanup with helper executable | PENDING | Helper child is spike-only; adjacent helper packaging and Tauri launch not integrated or validated. |
| D5.1-08 | Summary display behavior | PASS for safe omission; product readability pending | Plain-text summaries remain; HTML summaries are omitted with unavailable state. HTML-to-text conversion requires separate dependency/product review. |
| D5.2-01 | RSS/Atom first-class columns, add panel, native reader UI, themes and column operations | NOT STARTED / UNAUTHORIZED | Requires explicit D5.1 review approval and separate D5.2 authorization. |
| D5.3-01 | Local JSON cache, refresh scheduling, active-workspace lifecycle and quality assurance | NOT STARTED / UNAUTHORIZED | Requires D5.2 and explicit D5.3 approval. |
| D4-PRODUCT | Bluesky and Reddit live product workflows and account-session acceptance | PENDING | Owner previously deferred live product acceptance while unavailable; D5 work does not alter that ledger. Product GO is not claimed. |
| D6-TECH | Startup, four-view memory, CPU and full Edge comparison thresholds | PENDING | Deferred D6 requirements remain mandatory for full Technical GO. |

## Current recommendation

D5.1C recommends **D5.2 GO for owner review only** because the pre-feed structural bypass and unbounded in-process DNS shutdown blockers have spike-level corrections and reproducible evidence. The packaging and genuine stalled-provider items above remain explicit integration limitations. No criterion in this ledger authorizes production dependency changes or D5.2 implementation by itself.
