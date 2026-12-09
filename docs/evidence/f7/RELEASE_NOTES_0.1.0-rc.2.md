# Polydeck+ 0.1.0-rc.2 — Windows Release Candidate

This is an unsigned Windows x64 review build, not a stable release.

## Changes since RC.1

- The Rewind overlay dims only its target column at approximately 65% black opacity and centers its clock, status, intensity and Cancel control vertically as a single group. The native overlay scales the group down to fit short or narrow content rectangles.
- Ordinary workspaces now have a hard limit of eight columns. The existing four-column default workspace remains unchanged; workspaces with up to eight columns are accepted by normal configuration load/save and horizontal navigation remains available.
- Workspace management and integrated Feed Rewind were positively owner-reported on RC.1. RC.2 makes the requested refinements; these owner observations are not expanded into unverified technical release passes.

## Outstanding validation

- Agent Windows synthetic checks loaded eight columns in ordinary mode, duplicated from seven to eight and deleted back to seven, opened/canceled Add Column at 7/8, navigated to the last column, and restored eight columns plus the horizontal viewport after restart. Physical resize/reorder at eight columns, Add form submission, Rewind cancel-button retest, process-family cleanup, DPI, settled resource use and long-running stability remain pending. The earlier 467,415,040-byte eight-view private-working-set measurement remains exploratory evidence, not a complete release gate.
- The original four-second cold-start target remains unmet. Active CPU and Edge comparisons remain pending.
- The per-user NSIS installer remains configured but was not built when Tauri CLI was unavailable. The direct executable and portable license-notice archive are supplied.
- RSS remains disabled. Semantic reading-position restoration remains deferred. Alt/Ctrl+wheel remains deferred.
- Full Technical GO and Product GO are not claimed.

## Review

Use the isolated disposable launcher:

```powershell
.\scripts\run_f7_3_rc2_review.ps1
```

It seeds four local synthetic fixture columns in ordinary (non-F4-review) capacity mode. Set `-InitialColumns 8` to start with eight. It uses new configuration and WebView2 profile roots beneath the ignored target directory and does not change `LOCALAPPDATA`.

See [the F7.3 owner refinement report](F7_3_RC2_OWNER_REFINEMENTS.md) for exact artifact hashes and evidence classifications.
