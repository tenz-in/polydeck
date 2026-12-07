# F4.2D — Functional Multi-Column Review Build

## Decision and scope

**Status: OWNER REVIEW PENDING. F4 is not accepted.** Baseline: `f6d306d` (F4.2C owner review failed). This package provides an explicitly enabled, editable, isolated eight-column review build. The ordinary product limit remains four columns. No RSS, F3, F5, F6, remote website injection, or production capacity change is included.

## Root-cause findings

### Add and duplicate

The prior F4.2C evaluation mode was deliberately fixed at eight: `can_add_columns` returned false whenever evaluation mode was active, evaluation state changes were not persisted, and its seeded layout began at the cap. This explains why the reviewed evaluation build could not add or duplicate columns; it was a fixed geometry demonstration rather than an editable review mode. This is supported by the baseline source, not by an owner runtime trace.

F4.2D replaces that fixed mode with `--phase-f4-review-mode`. It starts a fresh run with two numbered bundled fixtures, allows edits up to eight, and persists only under four explicit disposable roots. The existing Add Column owned dialog opened at runtime and displayed the bundled fixture URL, the next title (`Synthetic fixture 3/8`), and the generic profile. The desktop interaction bridge misrouted clicks on the owned modal to an unrelated Edge window; the Add submit action was not completed. Save, duplicate and delete therefore remain runtime pending.

One controlled runtime run loaded eight persisted bundled synthetic columns from the disposable review root. Accessibility output showed all eight numbered fixture documents and an `8/8` capacity state. This verifies that the review configuration can load at the cap; it does not prove that horizontal movement or editing works.

### Horizontal navigation

The prior scrollbar root cause is **not yet established**. Earlier source and unit tests did not capture physical input or the actual native bounds after a requested move. No F4.2D pointer-drag record was obtained because the desktop bridge's coordinate mapping landed outside the target Polydeck window. We therefore do not attribute the failure to WebView interception, stale state, command routing, geometry, or clipping.

The review build now records a bounded, privacy-safe event trail in `diagnostics/horizontal-interaction.jsonl`. It correlates physical pointer events, slider value/range, shell header rectangles, command ID/source, Rust-accepted requested offset, viewport/content/max offsets, expected native geometry, and actual native WebView2 bounds read back after layout. It records error categories only; it does not store URLs, content, titles, raw errors, profile paths, or authentication data. The file is capped at 512 KiB with one previous-file rotation.

Interpret the first missing or divergent stage as follows:

| Evidence | Likely failing boundary to investigate |
|---|---|
| No trusted `pointerdown` / `pointermove` | Pointer did not reach the shell range control (window stacking/routing or hit target). |
| Pointer events but no range `input` | Range interaction or browser input processing. |
| `input` with no `command-start` | Shell event wiring/coalescing. |
| `command-start` then `command-error` | Command rejection, registration/permission, persistence, or native apply; sanitized category is recorded. |
| Rust accepted but no `native-bounds-applied` | Persistence or native layout application did not complete. |
| Applied actual bounds differ from expected bounds | Native coordinate conversion, clipping, or WebView bounds application. |
| Native bounds and shell headers move together but display appears static | Visual composition/clip behavior requires host screenshot and comparison. |

The review-only First / Middle / Last controls call the same Rust `set_horizontal_viewport` command and geometry application path as the range control, with `source=direct`. They are intended to separate input-path failure from native geometry failure. Their runtime invocation also remains pending.

## Implementation summary

- One authoritative limit source: `workspace::MAX_COLUMNS` (4) and `workspace::REVIEW_MAX_COLUMNS` (8), selected by review mode. Snapshot, add, restore, duplicate, menu/shell enablement, and review persistence use this limit.
- Normal product mode remains four columns and continues using the existing configuration/profile locations.
- Review mode requires separate config, profiles, RSS cache, and diagnostics sibling roots under a unique `run-*` directory. The launcher creates a fresh GUID root, does not override `LOCALAPPDATA`, and prints the log path. A small manifest binds subsequent runs to those same disposable roots.
- A fresh review run starts with two `Synthetic fixture 1/8` and `2/8` local WebViews. Add Column remains the existing owned dialog and uses the same production column creation path. Duplicate, remove, edit, reorder and resize use the existing application paths.
- Production security boundaries remain: website views have no shell command capabilities; the synthetic route is allowed only in explicit review mode; no external page code or styles are injected.
- The scrollbar and review shortcuts are hidden/disabled when the Rust snapshot reports no positive scroll range. Horizontal navigation does not select a column or recreate a WebView in the source path.

## Runtime evidence

| Check | Result | Evidence / limit |
|---|---|---|
| Launch exact release binary in isolated review mode | PASS | Window title identified `Polydeck+ — F4.2D Review`; review manifest records mode and disposable roots. |
| Fresh review starts with fewer than four columns | PASS | Runtime accessibility tree showed two numbered local synthetic fixture columns. |
| Fixture content is synthetic and locally bundled | PASS | Both initial WebViews rendered the test fixture; it displayed shared generic-profile marker and external shell-command denials. No authenticated Polydeck profile was used. |
| Add Column opens native owned dialog below cap | PASS — open only | Runtime dialog rendered correct URL, title and generic profile. Submission was not completed. |
| Eight configured columns can load in review mode | PASS — startup only | Separate disposable configuration rendered eight numbered fixture documents; shell reported `8/8`. |
| Add/duplicate/remove/edit/reorder in review mode | PENDING | Add submit and menu actions could not be targeted by the UI bridge. |
| Physical scrollbar drag first-to-last | PENDING | No physical interaction trace. The instrumented log is ready for host capture. |
| First/Middle/Last direct geometry path | PENDING | Controls are present at eight columns; interaction unavailable in agent UI bridge. |
| Headers/content remain aligned; no reload or selection snap | PENDING | No accepted viewport command could be issued and observed end-to-end. |
| Independent vertical scroll and returning views without reload | PENDING | Not exercised in this package. |
| Automated regression suite | PASS | See test results below. |

Agent UI limitation: the accessibility bridge exposed the review window but did not target child controls consistently. Attempts to operate an owned dialog were translated to screen coordinates over an unrelated Edge window; no further input was sent. The test used only synthetic review profiles/configuration. Existing personal profiles and workspaces were not read or changed. Runtime evidence does not support a claim that the horizontal scrollbar works.

## Reproduction

From the repository root in an ordinary PowerShell session:

```powershell
.\scripts\run_f4_2d_review.ps1
```

The script starts the release executable at `target\f4_2d_review_build\release\polydeck-plus.exe` directly, creates fresh config/profile/cache/diagnostic roots, and prints a run ID and log path. Build first if needed:

```powershell
cargo build --release --offline --target-dir target/f4_2d_review_build --bin polydeck-plus
```

Owner review procedure:

1. In the `2/8` fixture window, add six columns through the Add button and submit each bundled default in its owned dialog. Confirm capacity reaches `8/8` and the Add/restore actions report the limit clearly.
2. Before reaching eight, open a column's native menu and duplicate it; remove a column and confirm capacity becomes available again. Edit a title and verify it survives closing/reopening the same review roots (`.\scripts\run_f4_2d_review.ps1 -RunId <printed-32-hex-run-id>` after the first process exits).
3. At eight columns, use the scrollbar from the first to last position. Confirm the first, middle and last synthetic labels move with the native content, selection does not change, and vertical scrolling remains within a column. Return to the beginning without reloading any fixture.
4. If the scrollbar still fails, retain the printed log path and send `horizontal-interaction.jsonl` (and `.previous.jsonl` if present). The numeric trace is designed to identify the first stage that stopped.
5. Close the review window normally. Keep the disposable roots until log review is complete; they are under ignored `target/f4_2d_review`.

## Automated validation

- `cargo fmt --check`: PASS.
- `cargo test --offline`: PASS — 41 application tests and 1 metrics utility test passed; the diagnostic launcher binary has no tests.
- `node --check web/app.js`: PASS.
- `node --check web/app-dialog.js`: PASS.
- `node --test tests/web/native-ui-exclusive.test.cjs`: PASS — 8 tests, including range gating, trace correlation, review capacity and native Add path assertions.
- `cargo build --release --offline --target-dir target/f4_2d_review_build --bin polydeck-plus`: PASS.

## Gate

The review build is ready for owner testing, but F4.2D is not accepted. The core outstanding criterion is actual scrollbar movement with correlated runtime evidence. Do not promote F4 or claim the eight-column workflow is accepted until owner confirmation and the pending runtime interactions are reviewed.
