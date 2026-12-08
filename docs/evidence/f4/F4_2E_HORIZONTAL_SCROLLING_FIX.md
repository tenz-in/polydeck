# F4.2E — Horizontal Scrolling Root-Cause Correction

## Status

**Owner accepted the horizontal correction. Full F4 acceptance remains pending.** This correction preserves the F4.2D editable review mode and four-column ordinary product limit. It changes only the command ACL wiring required for horizontal viewport movement and its review-only trace.

### Owner review update

At the F4.3 review, the owner confirmed that horizontal scrolling now works and accepted the F4.2E correction. This updates the correction gate only. It does not pass the remaining eight-column resource, lifecycle, independent vertical-scroll, state-retention, workspace-persistence, or product acceptance requirements.

## Diagnostic analysis

The latest local F4.2D run is `run-822d86a6b40442119e1a403f5e7ae007`. It contains no `horizontal-interaction.jsonl` or rotated trace. Its `ui-failures.log` contains a `workspace-menu` failure, which is unrelated to the scrollbar. There is therefore no owner pointer event, requested offset, Tauri error response, Rust offset, or native bounds record to attribute to a specific runtime stage. The prior F4.2D report's log was also absent. The owner’s failed physical scroll is not directly represented in a trace.

Source/configuration inspection found a concrete command-permission defect:

1. `set_horizontal_viewport` and `record_review_horizontal_trace` were present in `generate_handler!`, so Rust registered the handlers.
2. Neither command appeared in `build.rs`'s `AppManifest::commands` list. Tauri therefore did not generate their custom ACL permissions.
3. Neither `allow-set-horizontal-viewport` nor `allow-record-review-horizontal-trace` appeared in `capabilities/shell.json`.
4. The only capability that grants the shell's local commands applies to webview label `shell`; remote website WebViews are not in that capability.
5. The JavaScript trace call deliberately swallowed errors, so the denied trace command produced no JSONL. The viewport invoke followed the normal command-error path and could not reach Rust geometry or native bounds application.

This establishes that both horizontal commands were unavailable to the shell capability at the command-invocation/ACL boundary. It explains the disabled scrolling behavior and the absent diagnostic file. It does **not** establish which physical input event reached the range control on the owner’s machine; no trace exists to prove pointer reception. Rust geometry, native bounds application, header synchronization and returned snapshot were not reached by a permitted command invocation.

## Correction

- Added both command identifiers to the Tauri `AppManifest` list so the generated permissions exist.
- Added only those two generated permissions to the `workspace-shell` capability, whose `webviews` allowlist remains exactly `[`"shell"`]`.
- Kept review trace writes gated by `state.review_mode`. The trace contains only bounded numeric layout/input data and sanitized categories; it has no site URL, content or authentication data.
- Added a regression test that checks both commands exist in the build manifest and shell ACL, and asserts the capability still targets only `shell`.
- Preserved the scrollbar, direct First/Middle/Last commands, geometry algorithm, column lifecycle, profiles, workspaces, view identities, and production capacity unchanged.

## Validation

| Check | Result | Evidence |
|---|---|---|
| Latest F4.2D scroll trace analysis | INCONCLUSIVE — no trace | Latest run directory has no horizontal interaction file. Missing stage is before any recorded pointer input; the current trace command was itself not ACL-authorized. |
| Registered command handlers | PASS — source | Both appear in `generate_handler!`. |
| Generated permission identifiers | PASS — build verification | `AppManifest` includes both commands; generated `allow-set-horizontal-viewport` and `allow-record-review-horizontal-trace` files are checked after the build. |
| Shell capability permits both | PASS — source + automated | Both allow entries added to `workspace-shell`; capability remains limited to `webviews: ["shell"]`. |
| Rust and UI regression suite | PASS — automated | 41 application tests + 1 metrics utility test; 9 shell UI tests. |
| Release build | PASS | `target/f4_2e_review_build/release/polydeck-plus.exe`. |
| Corrected executable runtime | PASS — agent-verified, disposable fixture | Ran `polydeck-plus.exe` from `target/f4_2e_review_build/release` with isolated review roots. Eight synthetic views were visible; no personal profiles or live sites were used. |
| Direct First/Last diagnostic geometry path | PASS — agent-verified runtime | The First and Last actions invoked the now-permitted command. The trace reached Rust acceptance, native bounds application and shell response at offsets 0 and 1,200; selected index remained 0. The Middle shortcut was not separately exercised. |
| Physical scrollbar pointer and range events | PASS — agent-verified runtime | `horizontal-interaction.jsonl` records pointerdown/move/up and range input/change. A drag moved the range from 0 to 1,181; a second drag reached 1,200. |
| Native bounds and header alignment | PASS — agent-verified runtime | At 1,181, Rust clamped/applied 1,180.8 logical pixels; sampled native X positions were -1,180.8, 19.2 and 919.2, matching expected positions and header positions. At 1,200 they were -1,200, 0 and 900. |
| Selection independence during horizontal scroll | PASS — agent-verified runtime | Selected column index remained 0 while the viewport moved to the last column. |
| No reload during horizontal movement | PASS — bounded runtime observation | No reload command or navigation event was emitted by either physical drag in the trace. This does not establish vertical-scroll independence or long-duration state retention. |
| Physical first-to-last scrolling | PASS — owner-confirmed | Owner confirms horizontal scrolling works and accepts the correction. The earlier disposable runtime trace records the final offset of 1,200 and synchronized native geometry. |
| Reproducible privacy-safe trace excerpt | PASS — saved evidence | [Sanitized runtime trace](F4_2E_RUNTIME_TRACE_SANITIZED.json) retains only numeric offsets, pointer events, headers and sampled native bounds; it omits URLs, page content and profile paths. |
| Duplicate behavior | PENDING — owner runtime | Owner has not explicitly confirmed duplication; the implementation path was preserved. |
| Vertical scroll independence and return-to-view state | PENDING | Not tested in this focused correction. |
| Normal shutdown | PASS — this disposable run | Close request, exit request and run-exit are recorded for PID 36908. `Get-Process polydeck-plus` returned no process afterward. This is a single run, not full lifecycle acceptance. |

## Owner review procedure

From the repository root, build (if needed) and run:

```powershell
.\scripts\run_f4_2e_review.ps1
```

The script prints a new run ID and diagnostic path and creates fresh configuration, profile, cache and trace roots under `target/f4_2d_review/run-<id>`. It does not change `LOCALAPPDATA`. The app starts with two numbered synthetic columns; add or duplicate columns up to eight, then use the physical scrollbar from the first to last position. Confirm that the numbered headers and content move together and that the selected column does not change. The agent-side runtime already demonstrated this movement in an isolated fixture run. Close the window normally; inspect the printed `horizontal-interaction.jsonl` if an action fails.

Interpretation: a missing `pointerdown` indicates input did not reach shell; pointer records without `input` indicate range-event behavior; `command-start` without `rust-command-accepted` indicates invocation/ACL; accepted Rust state without successful applied bounds indicates native application; mismatched actual native bounds identify geometry; mismatched shell-header positions identify shell synchronization. The corrected build should emit a complete record chain for direct actions even if physical pointer movement still fails.

## Gate

The command ACL root cause is fixed and the corrected physical scrollbar has now been exercised in the agent's Windows runtime using only synthetic fixtures. The trace confirms the complete pointer → range → Tauri command → Rust geometry → actual WebView bounds → header response path through the final offset. This is agent runtime evidence, not owner acceptance. F4.2E stops at the owner review gate; F4 is not accepted, and duplication, vertical-scroll independence and other F4 criteria remain pending. No F5/F6 work begins here.
