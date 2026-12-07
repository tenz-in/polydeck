# D7 — Conditional PoC Closure

**Decision status:** OWNER-APPROVED conditional closure and Windows-only Phase F progression (2026-12-07)
**Approval baseline:** `431073d`
**Scope:** Windows desktop Polydeck+ only  
**Phase E decision:** Complete; F1 in progress

## Executive decision

The Rust/Tauri/native WebView2 architecture has demonstrated the fundamental feasibility of a local, multi-column Windows workspace browser. The owner has verified the core Bluesky and Reddit workflows, profile creation and switching, four simultaneous live website columns, independent column reordering, and unequal-width resizing. The corrected security and process-attribution regression suite passes.

This evidence supports the project review's recommendation to close the PoC conditionally and move to a bounded Windows product-development plan. It does **not** establish production readiness:

- **Full Technical GO: NOT ACHIEVED.** The available cold-start median is 8,619 ms against the unchanged 4,000 ms target. Four-view idle private working set passes; representative active CPU and the Edge comparison are pending. Shutdown usually completed quickly in observed runs, but one warm run exceeded the 30-second observation; exact natural exit time and cause remain unresolved.
- **Product GO: PENDING.** Bluesky custom feeds and login persistence, Reddit login persistence, and ordinary website authentication persistence remain unverified by the owner.
- **Conditional closure and progression are OWNER-APPROVED** as of 2026-12-07. The approval authorizes Windows Phase F development only, not production release.

Architectural feasibility and production readiness are separate conclusions. A conditional transition may authorize limited Windows development while the full Technical GO and Product GO gates remain open; it cannot convert any failed, incomplete, or untested criterion into a pass.

## Accepted evidence

### Technical

- Native Rust/Tauri shell with multiple native WebViews and Rust-owned geometry has been demonstrated on Windows.
- Shared and isolated WebView2 profile behavior and the shell-only privileged capability boundary have prior accepted security evidence. Automated tests continue to cover local-shell origin restrictions, website command denial, external URL policy, workspace validation, and RSS DTO safety.
- Four-view idle private working set was **212,938,752 bytes** after five minutes settling and five minutes measurement, below the unchanged **1,200,000,000-byte** threshold. One- and two-view idle resource samples are recorded as descriptive scaling evidence.
- A corrected cleanup harness now requires a fresh active process snapshot with matching PID and creation time. This removes the earlier false-positive attribution caused by querying terminated process handles.
- In a focused four-view run, the tracked family was absent 1,420 ms after normal close; seven warm closes completed in 1,440–3,042 ms.
- Automated regression suite, formatting, JavaScript syntax checks, and release build passed at the D6.3B baseline.

### Product

Owner-verified on an ordinary Windows host:

- Bluesky main feed and one list.
- Reddit home feed and one subreddit.
- Four simultaneous live website columns.
- Profile creation and switching, column reordering, unequal-width resizing and persistence.
- External links opening in the default browser, approved blue palette, and ordinary interaction after D6.2E recovery.

Personal-feed screenshots were not published. No credentials, cookies, tokens, or personal browser storage were inspected.

## Criteria not passed or still open

| Criterion | Current status | Required handling |
|---|---|---|
| Cold startup: median ≤4,000 ms over ten valid launches | **NOT MET by available result:** 7/10 valid, median 8,619 ms; full ten-trial result incomplete. The remaining three values cannot bring the ten-value median under target. | Preserve the threshold. F1 profiles and optimizes startup; F6 repeats the full acceptance measurement. |
| Four-view idle private working set ≤1.2 GB after five-minute settling | **PASS:** 212,938,752 bytes. | Preserve as a release criterion and regression guard. |
| Representative active CPU mean ≤35% over final five minutes of a 15-minute four-view workload | **PENDING:** earlier static fixture is exploratory; a short interactive attempt was rejected. | F1/F6 owner-run or interactive-host validation. |
| Equivalent Microsoft Edge benchmark: ordinary tabs and simultaneously visible windows | **PENDING.** | F6 using identical workload, hardware, duration, authentication state, and process-family attribution. |
| Normal shutdown and WebView2 family cleanup | **INCONCLUSIVE:** one warm run had the root plus 15 WebView2 processes active at 30 seconds; original PIDs were absent at 285.1 seconds, exact natural exit times unknown. One-/two-view cleanup traces are incomplete. | F1 establishes a repeatable natural-exit bound and closes the cause or records a justified platform limitation. Do not force-kill processes. |
| Duplicate-instance and same-profile conflict behavior | **PENDING.** | F1 tests only disposable profiles/configuration and defines safe behavior. |
| Bluesky custom feeds and session persistence; Reddit session persistence; ordinary-site login persistence | **PENDING owner verification.** | Manual owner checks; no credential or storage inspection. |
| Additional D6 RSS reader/helper/runtime checks | **PENDING; RSS disabled.** | Remain outside core release scope unless the owner explicitly reprioritizes RSS. |
| Remaining UI, display scaling, theme, toolbar recovery and broad authenticated live-site checks | **PENDING where not owner-verified.** | Preserve individual statuses in the [D6 acceptance ledger](evidence/d6/ACCEPTANCE_LEDGER.md); validate in the assigned Phase F packages. |

The existing detailed evidence remains authoritative: [D6.3C decision package](evidence/d6/D6_3C_POC_DECISION_PACKAGE.md), [D6.3 QA report](evidence/d6/D6_3_INTEGRATION_PERFORMANCE_QA.md), [acceptance ledger](evidence/d6/ACCEPTANCE_LEDGER.md), and [risk register](evidence/d6/RISK_REGISTER.md).

## Owner decision — 2026-12-07

The owner explicitly selected Option B of the Phase E decision: accept Phase D and the PoC as **conditionally closed**, authorize Windows-only Phase F product development in the approved package order, and retain Rust, Tauri and native WebView2 as the preferred architecture. This authorization permits product development only; it does not authorize production release or production support commitments.

The following gates and limitations remain in force:

1. Full Technical GO as outstanding until every mandatory technical criterion, including the original startup, memory, CPU, shutdown, security and comparative benchmark gates, is satisfied.
2. Product GO as outstanding until the owner-required Bluesky, Reddit, authentication, workspace, and daily-use workflows are accepted.
3. RSS disabled unless separately reprioritized and its essential security/lifecycle validation passes.
4. No Android, browser extension, standalone webapp, backend, social API integration, scraping, or dedicated publishing functionality in Phase F.

### F1 progress since the conditional closure

The F1 report adds one four-view disposable fixture startup measurement of 7,350 ms and identifies first website WebView initialization (5,740 ms) as its largest recorded stage. This diagnostic sample does not replace the historical seven-launch 8,619 ms median or pass the ten-launch ≤4,000 ms criterion. Two disposable four-view normal exits were observed at 1,664 and 1,666 ms after close; the prior 285.1-second follow-up observation remains unresolved because its exact natural exit time was not captured. A named-mutex guard protects shared config/profile roots and its collision behavior passes a Windows unit test; a simultaneous second-process UI test and owner authentication-persistence verification remain pending. Details are in the [F1 reliability report](evidence/f1/F1_RELIABILITY_REPORT.md) and [acceptance ledger](evidence/d6/ACCEPTANCE_LEDGER.md).

**Formal disposition:** Phase D / the PoC is **conditionally closed**. Phase F begins with F1. Full Technical GO and Product GO remain outstanding. This approved progression does not waive, relax or reclassify any criterion. RSS remains disabled, and the approved scope remains Windows-only.
