# F4 Acceptance Ledger

Statuses below describe F4.1 evidence only. No production multi-column-overflow implementation has been authorized or accepted.

| ID | Requirement | Status | Evidence / limitation |
|---|---|---|---|
| F4.1-OWNER-01 | Record F4 authorization and defer F3/state-retention/tray | PASS — owner decision | F4 authorized from baseline `830408e`. F3 remains deferred, Issue #2 stays open; no further F3 research authorized. |
| F4.1-SOURCE-01 | Inspect existing geometry, limits and workspace schema | PASS — pinned source review | `MAX_COLUMNS = 4` in `src/main.rs` and `src/workspace.rs`; config v3 stores stable column/layout/profile fields but not horizontal viewport offset. Current narrow breakpoint is 900 logical px. |
| F4.1-CLIP-01 | Verify WebView2 partial edge clipping | PASS — focused runtime observation | Three synthetic WebViews under the Tauri window showed left and right edge clipping. No all-scale, resize or production scroll viewport test. |
| F4.1-OVERLAP-01 | Prove adjacent WebView geometry never overlaps in full layout | PENDING | Probe used non-overlapping static test rectangles. Production translated geometry, reorder, resize and DPI rounding not implemented or verified. |
| F4.1-INPUT-01 | Alt+wheel horizontal scrolling over WebView2 content | PENDING; parent-window-only route FAIL | Isolated probe showed normal vertical page movement but zero wheel events at the top-level subclass. No reliable production gesture path established. |
| F4.1-INPUT-02 | Preserve ordinary vertical wheel behavior | PASS — focused runtime observation | Vertical scroll moved only the targeted fixture. No website content modified. |
| F4.1-INPUT-03 | Horizontal wheel and precision touchpad route | PENDING | Not exercised; host/browser gesture handling can consume these before parent delivery. |
| F4.1-SHELL-01 | Align horizontally translated shell headers/dividers with native content | PENDING | No production changes made. Proposed a single Rust-authoritative offset and common rounded edge geometry. |
| F4.1-NARROW-01 | Preserve selected-column narrow mode and focus behavior | PENDING | Source behavior reviewed; no horizontal overflow implementation or runtime transition test. |
| F4.1-CONFIG-01 | Non-destructive schema growth, offset persistence and recovery | PENDING | Config v3 unchanged. Proposed additive versioned migration and stable column anchor. |
| F4.1-RESOURCE-01 | Benchmark 4/8/12/16/24 configurations | PENDING | No new count benchmark run. Existing accepted 4-view private working-set result is 212,938,752 bytes; it is not extrapolated. Candidate 8 is the first F4.2 evaluation ceiling. |
| F4.1-LIFECYCLE-01 | Bound workspace switch and view creation/destruction lifecycle | PENDING | Existing code creates destination views before old views close; transient count may be old+new workspace. Proposed bounded switch review. |
| F4.1-SECURITY-01 | Preserve security, profiles and capability boundaries | PASS — scope/source review | No production profile/config/capability or dependency changes. Probe uses local synthetic pages and explicit disposable profile root; no page-to-host commands. |
| F4.1-PROBE-01 | Build and run isolated native input prototype | PASS — limited | Standalone probe built with offline pinned deps; three local views rendered; ordinary scroll isolated; parent message path not observed. Complete descendant process attribution is pending. |
| F4.1-FAMILY-01 | Verify normal complete WebView2 family cleanup | PENDING | Probe root/window closed normally and direct app PID no longer appeared. CIM process-family query was denied; profile is retained in ignored `target/`. |
| F4.1-PERF-01 | Preserve original startup/resource acceptance gates | PASS — ledger carry-forward | Cold startup still not met (median 8,619 ms across seven valid samples); four-view idle memory passed at 212,938,752 bytes; active CPU and Edge comparison remain outstanding. |
| F4.1-GATE-01 | Recommend F4.2 progression and production count | CONDITIONAL GO | Bounded F4.2 prototype only, after input-routing gate or explicit owner scope change. Keep production limit at four until eight-view resource, lifecycle and geometry gates pass. See [F4.1 report](F4_1_EXTENDED_WORKSPACE_ARCHITECTURE.md). |
