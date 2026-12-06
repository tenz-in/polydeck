# D6 Acceptance Ledger

**Updated:** 2026-12-06  
**Status:** D6 not started; requirements retained for the approved D6 phase. No item is passed by D5 code tests unless stated.

| ID | Acceptance criterion | Status | Evidence / notes |
|---|---|---|---|
| D6-TECH-01 | Cold-start median ≤4,000 ms across ten valid launches | PENDING | Phase C result files were missing/invalid; existing Rust utility retained. |
| D6-TECH-02 | Four-view idle private working set ≤1.2 GB after five-minute settling | PENDING | Use process-family private working set, not private bytes or total working set. |
| D6-TECH-03 | Representative active CPU mean ≤35% during final five minutes of 15-minute run | PENDING | Four native fixture views; preserve raw attribution evidence. |
| D6-TECH-04 | Full Edge comparison: ordinary tabs and simultaneously visible windows | PENDING | Equivalent sites, authentication, duration, hardware, and rendering workload. |
| D6-TECH-05 | Fresh advisory audit against current advisory database | PENDING | D5.1C local cached DB was stale. Include production root lockfile and packaged dependencies. |
| D6-TECH-06 | Packaged build launches the self-hosted DNS helper and reaps it within approved deadline | PENDING | Release executable protocol smoke with `localhost` passed during D5; installer/package lifecycle not tested. |
| D6-TECH-07 | Integrated refresh: helper-backed DNS, pinned connector, parser, bounded cache and stale fallback | PENDING | Controlled HTTPS spike tests pass. Native application refresh path still needs isolated end-to-end runtime proof. |
| D6-TECH-08 | Reader/article route isolation, DTO generation guard, Back restore, permissions/popups, and profile cleanup after WebView2 lock release | PENDING | Source and route unit tests exist; native reader/article round trip and cleanup remain unverified. |
| D6-TECH-09 | RSS memory/CPU contribution and extra article WebView profile cost | PENDING | Measure one/two/four RSS views and lazy article surfaces with bounded controlled feeds. |
| D6-PRODUCT-01 | Bluesky main feed, lists and custom feeds accepted in independent shared-session columns | PENDING | Owner-deferred manual validation; do not infer from prior authenticated smoke tests. |
| D6-PRODUCT-02 | Reddit personalised home and communities accepted in independent shared-session columns | PENDING | Owner-deferred manual validation; no account modifications. |
| D6-PRODUCT-03 | Broad ordinary-site authentication compatibility and persistence | PENDING | Use safe fixture/account and manual sign-in if necessary. |
| D6-PRODUCT-04 | RSS usability, refresh defaults, plain-text summary behavior and narrow-column daily use | PENDING | HTML summary conversion is excluded; review whether explicit omission is adequate. |
| D6-PRODUCT-05 | LinkedIn mandatory compatibility | NOT REQUIRED | LinkedIn remains optional exploration. |
| D6-GATE | Full Technical GO and Product GO assessed independently | PENDING | Both gates must pass before production development; D4 live product acceptance remains pending. |

## Evidence rule

Record PASS, FAIL, PENDING or INCONCLUSIVE separately. Missing, invalid, exploratory or source-only evidence cannot satisfy a runtime acceptance criterion. Do not repeat already accepted workflows without a regression reason. Product GO is not claimed.
