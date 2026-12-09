# F7.3 — Windows RC.2 Owner Refinements

**Baseline:** `1a25ef3` — Polydeck+ 0.1.0-rc.1
**Candidate:** `0.1.0-rc.2`
**Gate:** Prepared for owner review. RC.2 owner acceptance is still pending.

## Owner feedback

The owner reports that workspace management and integrated Feed Rewind worked well in RC.1. These are positive owner observations about RC.1; they do not constitute acceptance of RC.2 or pass every technical runtime criterion.

The two requested RC.2 refinements are implemented:

- The Rewind overlay's complete clock/status/intensity/cancel group is centered in the target column content rectangle. Its black scrim alpha is 166/255 (65.1%). Foreground artwork and controls remain fully opaque. The same calculated button rectangle drives hit testing and painting. Layout tests cover 100% and 200% DPI plus a short/narrow rectangle.
- The ordinary per-workspace hard limit is eight. Rust `workspace::MAX_COLUMNS` is authoritative for validation and runtime capacity in both ordinary and review modes. The initial default remains four. The existing version-5 JSON schema accepts and round-trips eight-column workspaces; nine is rejected. The shell displays Rust's `columnLimit` value instead of keeping its own count.

No schema migration was needed: the serialized fields are unchanged, and version-5 configurations with up to eight columns now validate. Four-column configurations remain compatible. The owner-directed capacity change does not pass or waive the existing resource, lifecycle, DPI or release gates.

## Agent Windows runtime evidence

All runs used the release executable and fresh disposable configuration, profile, cache and diagnostics roots under the ignored `target/f7_3_rc2/review-runs/run-*` tree. The launcher did not pass either F4 review-mode flag and did not override `LOCALAPPDATA`. Each seeded column used the bundled `tauri.localhost/site-probe.html` fixture and the disposable `generic` profile. The fixture showed the shell-command denials. No personal profile, live website, credential or authentication data was accessed.

- **Eight columns in ordinary mode:** a normal-mode launch loaded all eight numbered fixture columns. The shell showed the Add action disabled at 8/8.
- **Capacity boundary:** a separate seven-column ordinary-mode run used the native column menu to duplicate a column. The eighth column appeared, the shell reported the 8/8 limit and disabled Add, and deleting that disposable duplicate returned to seven. Add Column opened at 7/8; it was canceled without saving and the workspace remained at seven. This did not submit an Add Column form.
- **Horizontal navigation and restart:** Previous/Next controls moved the workspace from offset 0 to its maximum offset 560 without changing selection. The last fixture was visible and Next was disabled. After normal close and relaunch against the same disposable roots, all eight columns and offset 560 were restored. The synthetic generic-profile marker also reported persistence across the restart; this is not evidence about Bluesky or Reddit authentication persistence.
- **Feed Rewind:** Strong on synthetic column 1 visibly showed the centered overlay over that column while neighboring columns remained undimmed. Its diagnostic log records 25 bounded calls, 15,160 CSS pixels moved, and safe `end-of-content` completion after 6.004 seconds. A separate Soft operation on synthetic column 7 records five calls, 3,290 CSS pixels moved, and normal completion. No external site was used.
- **Close:** the review windows were closed through normal UI. Direct launcher sessions returned exit code 0. One diagnostic recorded `run-exit` 443 ms after `window-close-requested`. This does not measure natural termination of the complete WebView2 process family; that release criterion remains pending. The host denied a read-only CIM process query, so no process-family attribution is claimed.

The runtime trace is sanitized and retained in [F7.3 RC.2 runtime trace](F7_3_RC2_RUNTIME_TRACE.txt). Synthetic UI screenshots were inspected during the review session but are not retained as repository files; no personal-feed screenshot was captured or published.

## Automated verification

- `cargo test --locked --offline`: **PASS**, 71 application tests and 2 metrics tests.
- `node --test tests/web/*.test.cjs`: **PASS**, 13 tests.
- `cargo test --manifest-path spikes\d5_1\Cargo.toml --offline`: **PASS**, 32 library tests and 4 helper-process tests.
- `cargo fmt --all -- --check`: **PASS**.
- PowerShell parser for all `scripts/*.ps1`: **PASS**.
- `node --check` for `web/app.js`, `web/app-dialog.js` and `web/site-probe.js`: **PASS**.
- `git diff --check`: **PASS**.
- Overlay tests verify the centered group, small-column fit, and alpha 166. Workspace tests verify ordinary eight-column serialization and reject over-capacity configuration.

The optimized offline release build completed. It retains two pre-existing dead-code warnings for `Config::validate` and `workspace::load`.

## RC.2 artifacts

- Executable: `D:\Projekte\Polydeck+\target\f7_3_rc2\release\polydeck-plus.exe` — 20,778,496 bytes.
- Portable x64 archive: `D:\Projekte\Polydeck+\target\f7_3_rc2\PolydeckPlus-0.1.0-rc.2-win-x64.zip` — 7,315,563 bytes. It contains the executable and Apache/third-party/filter-list license notices; it does not bundle the WebView2 runtime.
- Executable SHA-256: `56B14B621451E5859598F7F57A24FAD99DB11C1AD4702B190F609019544CD305`
- Archive SHA-256: `1B0BC9F641346E292B077E91AC99F5899E7247EEA5E5136B4C977BE8BABB0D4D`
- File metadata reports ProductName `Polydeck+` and ProductVersion/FileVersion `0.1.0-rc.2`.

Direct ordinary launch:

```powershell
& 'D:\Projekte\Polydeck+\target\f7_3_rc2\release\polydeck-plus.exe'
```

Isolated fixture review:

```powershell
.\scripts\run_f7_3_rc2_review.ps1 -InitialColumns 8
```

The review script creates fresh disposable roots and uses local synthetic content; it is not a daily-use launcher. `cargo tauri --version` reports that the `tauri` subcommand is not installed, so the NSIS installer could not be emitted in this environment. The direct executable and portable archive are available.

## Remaining acceptance status

**Verified for this RC.2 package:** source/automated ordinary eight-column cap, eight-column fixture load, duplicate-to-eight/delete-back, Add dialog open/cancel, fixture horizontal movement and saved viewport restoration, generic fixture marker persistence, and two bounded synthetic Rewind operations. The centered 65.1% scrim was observed in the synthetic runtime.

**Still pending or not re-run for RC.2:** Add Column submission; physical divider resizing and reorder at eight columns; all eight-column focus/narrow/DPI/theme paths; Rewind cancel-button interaction after the geometry change; full process-family cleanup and duplicate-instance conflict runtime; settled eight-view memory/CPU and stability; live-site behavior; authentication persistence; and all previously outstanding Windows release gates. Prior owner-approved functionality remains recorded at its original evidence level.

The historical cold-start median target remains unmet; the single fresh-root startup sample in this review is not a benchmark result. Active CPU, full Edge comparisons, RSS runtime security/lifecycle, fresh dependency audit, installer behavior and Product GO remain pending. See the [acceptance ledger](../f4/ACCEPTANCE_LEDGER.md) and [Windows release criteria](../../WINDOWS_RELEASE_ACCEPTANCE_CRITERIA.md).

## Decision

RC.2 is **ready for owner review**, not release acceptance. The ordinary eight-column limit is enabled by explicit owner product decision and has focused synthetic runtime evidence. Full Technical GO and Product GO remain outstanding. No public stable release or tag was created. F3 remains deferred; Android remains unstarted.
