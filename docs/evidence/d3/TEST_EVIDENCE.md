# D3 workspace management runtime evidence

**Date:** 2026-12-06  
**Environment:** Windows 11 desktop, disposable configuration and WebView2 profile roots, controlled local fixture only.

## Results

| Check | Result | Evidence |
|---|---|---|
| Create workspace | PASS | Created Reading from the active selected column; it opened with one independent fixture view. |
| Add columns / preserve profile association | PASS | Added a second column. Both columns referenced the same shared profile group. |
| Unequal per-workspace widths | PASS | Dragged the two-column divider. JSON recorded relative widths 0.6168831169 and 0.3831168831. |
| Duplicate workspace | PASS | Reading copy restored two columns, order, shared profile IDs, selected column, and unequal widths under new stable IDs. |
| Switch between workspaces | PASS | Switched between the four-column Personal layout and two-column layouts. Fixture marker state followed the persistent profile group. |
| Restore active workspace after restart | PASS | One restart restored Personal with four columns and its selected column. A second restart restored Reading copy with two columns and the 62/38 divider value. |
| Configuration content | PASS | Inspected only disposable workspace JSON. It contained layout/profile references and theme; no credentials, cookies, tokens, browsing history, or runtime WebView labels. |
| Normal shutdown | PASS | Closed the native window normally; the Polydeck process disappeared before the next launch. The final rebuilt binary succeeded after shutdown. |
| Config serialization and validation | PASS | Ten Rust tests passed. Tests cover serialization, invalid URL/profile/layout values, corrupt-file preservation, safe atomic replacement, native navigation boundary, fixture route, and reorder state. |
| Malformed-config startup fallback | PENDING | Parser rejection and backup preservation are automated; a separate full application launch against corrupt JSON was not performed. |
| Workspace deletion / profile preservation | OWNER-VERIFIED PASS | On 2026-12-06, the owner confirmed successful workspace deletion during manual application testing. Agent evidence also shows the disposable config no longer contained `Reading copy`; the app status reported “Deleted workspace; browser profiles were preserved.” The disposable profile root still exists, and fixture profile markers remained available after restart. No authenticated profiles were touched. |
| Delete confirmation prompt | PENDING | The owner confirmed successful deletion, but did not explicitly confirm seeing/interacting with the confirmation dialog. It remains unverified. |
| Privacy-safe Personal screenshot | PASS | [workspace-personal.jpg](workspace-personal.jpg) captures the four-column local fixture layout and workspace manager. It contains no authenticated personal feeds. |
| Privacy-safe Reading screenshot | PENDING | The restored unequal two-column layout was validated earlier, but a second repository image was not saved. A separate screenshot-only config launch did not yield a stable window in the capture session. |

## Test limitations

The host PowerShell DNS request for example.com returned **Access denied** and HTTPS connectivity returned false. External site rendering remains pending. A manual PowerShell procedure is in the D3 implementation ledger in PHASE_D_DETAILED_DESIGN.md.

The narrow selector was cycled through all four fixture columns. Continuous native border resize across the 900 logical-pixel breakpoint, 100% display scale, and a live Windows System-theme change remain pending. Workspace-switching, width restoration, and restart checks passed in the original D3 runtime; exact scroll-position restoration is not promised.

No default authenticated profile was used. All runtime tests used disposable profile/config roots outside the repository. Existing authenticated Bluesky and Reddit profiles were not read, copied, or changed.
