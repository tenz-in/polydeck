# F4.3 — Final Multi-Column Integration and Acceptance

## Status

**F4 owner functional review: positive, with Alt/Ctrl+wheel deferred; full F4 technical acceptance remains conditional.** The owner confirms successful functional testing of the extended multi-column review build except modifier-wheel horizontal navigation. This records the owner’s functional review only; it does not satisfy separate eight-column resource, lifecycle, persistence, DPI, or other unverified technical gates. Ordinary production capacity remains four columns.

## F4.2E decision carried forward

The owner confirms the root cause was missing Tauri command-manifest and shell-capability permissions. The correction is preserved. It adds only `set_horizontal_viewport` and the review-only `record_review_horizontal_trace` to the generated command manifest and the `workspace-shell` capability. That capability remains targeted at the local `shell` WebView; external website WebViews remain unprivileged.

## Command permission audit

An automated check now compares the production `generate_handler!` registrations, `build.rs` command manifest, generated command permissions, capability WebView labels, literal frontend calls, and the reviewed dialog dispatch allowlists. It asserts exact capability command sets, rejects wildcard entries, and prevents commands from being granted to remote website surfaces.

Current audit: **45 registered commands, 45 manifest entries, and a matching narrow capability grant for every registered command; no extra capability command grants.** The six capabilities are scoped to the shell or the corresponding owned local dialog. Remote website WebViews receive no shell or dialog commands. This is an automated source/configuration regression check; it is not a runtime security penetration test.

## Acceptance matrix

| Requirement | Status | Evidence and limitation |
|---|---|---|
| F4.2E horizontal scrolling correction | **PASS — owner-confirmed** | Owner confirms horizontal scrolling works and accepts the ACL root-cause correction. Earlier agent Windows trace reached the final offset with actual native bounds and synchronized headers. |
| Owner-reported add and delete | **PASS — owner-confirmed** | Owner confirmed creating multiple columns and deleting columns in F4.2D. |
| Duplicate a column | **PENDING** | Owner has not explicitly confirmed duplication; no successful end-to-end runtime action is recorded here. |
| Resize individual columns | **PASS — previously owner-confirmed** | Earlier owner acceptance records interactive divider resizing and unequal-width persistence. Eight-column review behavior is not separately confirmed. |
| Reorder columns | **PASS — previously owner-confirmed** | Earlier owner acceptance records column reordering. Eight-column review behavior is not separately confirmed. |
| Previous/Next and selection independence at eight columns | **PASS — automated geometry; runtime PENDING** | Rust tests cover endpoint geometry and do not change selected identity. Final eight-column mouse/keyboard runtime matrix is incomplete. |
| Physical scrollbar movement first-to-last | **PASS — owner-confirmed** | Owner explicitly accepts the F4.2E correction. Earlier sanitized runtime trace records offset progression through 1,200 and matching WebView bounds. |
| Independent vertical scroll and retained live page state during horizontal movement | **PENDING** | No complete eight-column runtime evidence verifies independent page scrolling and revisiting previously visible live views. Source path updates bounds without recreating views. |
| Focus mode and narrow-window mode with eight columns | **PENDING** | Automated state/geometry coverage exists; full native runtime interaction remains outstanding. |
| Menus and owned dialogs in eight-column review | **PENDING** | A disposable two-column run rendered Add Column and closed it with Escape; the UI bridge could not activate the submit control. Other menus/dialogs were not exhaustively exercised in the final matrix. |
| Horizontal viewport persistence across restart | **PENDING** | Serialization and migration are covered by automated tests. A complete controlled restart assertion is not recorded as validated evidence. |
| Multiple workspace switching and persistence with eight columns | **PENDING** | Not completed in the final runtime matrix. Four-column legacy configuration compatibility is covered by existing migration/serialization tests. |
| DPI, live window resizing, process-family cleanup and long lifecycle | **PENDING** | A disposable application close recorded window-close, exit-requested and run-exit, with no remaining app PID observed. This is a single app-process observation, not full WebView2 family cleanup or a scaling/resize matrix. |
| Four- and eight-view settled memory/CPU | **PENDING** | No settled matched-duration F4 measurements. Earlier short startup snapshots are exploratory and cannot substitute for idle/active settled samples. The existing Phase C four-view private-working-set pass remains separately accepted; it is not an eight-view result. |
| Permission regression check | **PASS — automated** | `tests/web/command-capabilities.test.cjs` plus `tests/web/native-ui-exclusive.test.cjs`: 12 tests pass. Exact local surface permissions and no wildcard grants are asserted. |
| Rust regression suite | **PASS — automated** | `cargo test --offline --target-dir target/f4_2e_review_build`: 41 application tests and 1 metrics utility test pass; launcher has no tests. |
| Build and formatting checks | **PASS — automated** | `cargo fmt --check`, `git diff --check`, and release build. |
| Ordinary product capacity of eight | **NOT APPROVED** | Four-/eight-view resource, lifecycle, and full functional validation have not all passed. `MAX_COLUMNS` remains four; explicit disposable review mode remains capped at eight. |
| Alt/Ctrl+wheel horizontal navigation | **DEFERRED — owner-approved product scope; technical route pending** | The owner defers modifier-wheel navigation as a backlog enhancement and requests revisiting native input routing during F6 only if relevant. This does not waive any F4 technical gate. Bounded source review found no supported interception seam exposed by the pinned Tauri/Wry child-WebView stack; no hook, private Chromium HWND access, or page injection will be introduced. |

## Runtime notes

The corrected F4.2E implementation has prior agent-side Windows runtime evidence for scrollbar drag and native geometry. The owner now independently confirms the scrolling correction. In the current bounded regression run, a disposable Add Column dialog rendered and dismissed with Escape; submit interaction could not be reliably targeted by the UI bridge, so column creation is not newly claimed from that run. A normal close emitted `window-close-requested`, `exit-requested`, and `run-exit`; this does not prove all descendant WebView2 processes were absent.

The review mode remains explicit and uses disposable config, profile, cache, and diagnostics roots beneath `target`. It does not override `LOCALAPPDATA`. No personal website profile, credentials, cookies, or workspace data were accessed. Temporary direct-navigation controls remain gated behind review mode and are not shown in ordinary product mode.

## Preserved performance gates

The existing release gates are unchanged: cold-start median ≤4,000 ms over ten valid launches; four-view idle **private working set** ≤1.2 GB after the approved settling period; representative active CPU mean ≤35% in the final five minutes of the approved 15-minute run; plus the full equivalent-workload Microsoft Edge comparison. No F4.3 result replaces private working set with working set/private bytes or treats fixture startup snapshots as settled measurements. Four/eight-view settled memory and CPU observations are required here, but no new numeric eight-view release threshold is invented by this report. All unavailable measurements remain pending and block any claim of full Technical GO.

## Alt/Ctrl+wheel decision

The pinned stack does not expose the documented WebView2 host-input option through an approved per-view seam. The parent-only route is not reliable because WebView2 consumes page wheel input. The dependable supported alternatives in the current product remain the horizontal scrollbar and Previous/Next controls.

**Owner product decision (this review):** defer Alt/Ctrl+mouse-wheel as a backlog enhancement and revisit supported native input routing during F6 only if relevant. The functional owner review is positive except for this gesture. F4 technical acceptance remains conditional on the outstanding matrix; deferral is not a technical waiver. No global hooks or private runtime internals are proposed.

## Build and owner-side review

Release executable:

```text
target/f4_3_review_build/release/polydeck-plus.exe
```

From the repository root, launch a fresh, isolated editable eight-column review workspace with:

```powershell
.\scripts\run_f4_3_review.ps1
```

The script prints its run ID and trace path. All four disposable roots are created under `target/f4_3_review`; `LOCALAPPDATA` is unchanged. The app opens with two numbered synthetic columns, allowing add, duplicate, delete, resize, reorder, navigation, and menu/dialog checks up to eight. Close the review window normally. Do not reuse or delete a profile directory until its process-family cleanup has been confirmed.

## F4.3 gate

Automated command-permission regression protection and the owner-accepted horizontal-scroll fix are complete. The owner has now positively reviewed the extended multi-column build’s functional behavior except modifier-wheel navigation. The production cap remains four because the required eight-view resource, lifecycle, persistence, DPI, and runtime matrix remains pending. F4 technical acceptance is therefore **conditional / not complete**. Alt/Ctrl+wheel is owner-deferred as a product enhancement, not a waived technical gate. F5.1 is now the active isolated feasibility package; F3 remains deferred, and F6/F7 roadmap items remain unstarted.
