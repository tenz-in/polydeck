# Phase E — Post-PoC Decision

**Status:** Decision proposal for owner review  
**Baseline:** D6.3C at commit `e811748`  
**Decision required before:** Phase F implementation

## Decision context

The PoC demonstrated the core architecture and primary multi-column concept. It did not achieve Full Technical GO or Product GO. The cold-start target is not met by the available seven-sample result; one warm run exceeded the 30-second cleanup observation; active CPU and Edge comparison are pending; and several owner product checks remain unverified.

The project review recommends conditional PoC closure to avoid an indefinite sequence of spike investigations. This is a request for an explicit owner decision, not a status change by implication.

## Options

| Option | Meaning | Assessment |
|---|---|---|
| A. Continue PoC investigations only | Keep Phase D open until every current technical and product criterion is complete. | Not recommended. It extends the PoC without a bounded product-development plan. The known cold-start miss and shutdown tail still need focused work, but can be addressed as F1 gates. |
| B. Conditionally close PoC and authorize bounded Windows Phase F | Accept architectural feasibility, begin Windows-only product development after explicit approval, start with reliability, retain every open criterion as a hard acceptance gate, and prohibit production release until the release criteria pass. | **Recommended.** It acknowledges demonstrated feasibility without claiming Technical GO or Product GO. |
| C. Stop or suspend the project | Preserve the repository and evidence without further implementation. | Valid alternative if the owner does not accept the current technical/product risk or Phase F cost. |

## Recommendation

Recommend **Option B**, subject to explicit owner approval of both:

1. Conditional closure of Phase D / the PoC.
2. The Phase F scope and ordering in [PHASE_F_PRODUCT_ROADMAP.md](PHASE_F_PRODUCT_ROADMAP.md).

The proposed scope remains Windows-first and keeps Rust, Tauri and native WebView2 as the preferred foundation. No architecture migration is proposed. F1 must address startup, shutdown, profile reliability, duplicate instances and diagnostics before the broader product scope expands.

## What conditional progression authorizes

If approved, conditional progression authorizes only the scoped Windows development packages described in Phase F. It does not authorize public release, production support commitments, a claim of Full Technical GO or Product GO, or any deferred platform or feature scope.

The following remain separate and outstanding:

- **Full Technical GO:** startup median ≤4 seconds across ten valid launches; four-view private working set ≤1.2 GB; representative active CPU mean ≤35%; comparative Edge benchmark; normal natural shutdown/process-family cleanup; security and profile-conflict validation; remaining mandatory lifecycle and release checks.
- **Product GO:** owner acceptance of Bluesky main/list/custom feeds and session persistence; Reddit home/communities and session persistence; ordinary website authentication; multiple independent columns; narrow-layout daily usability; workspace/layout behavior; stability and security.

The four-view memory criterion is already passed and must remain a regression check. No failed, pending, exploratory, or source-only result is reclassified as passed.

## Phase E exit gate

Phase E remains open until the owner explicitly chooses one option. If Option B is chosen, record the approval and date, freeze the approved Phase F scope, and proceed to F1 planning/implementation. If Options A or C are chosen, update the roadmap and stop or continue only within that decision.

Until that approval arrives, Phase F implementation remains unauthorized.
