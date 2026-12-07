# F2.3 — Final UI/UX Refinement

**Status:** implementation and automated checks complete; native UI appearance/runtime review pending. F3 has not started.

## Owner decision

The owner tested the F2.2C release and confirmed the three reported regressions are resolved. F2.2C is recorded as **OWNER-ACCEPTED** in the roadmap and acceptance ledger. This does not convert its individually unverified focus, DPI, repeated interaction, geometry, startup/shutdown, or security checks into PASS.

## Concise audit findings

- The five owned dialogs share the approved Edit Column typography, blue design tokens, field styles, button sizes, focus ring and error treatment through the bundled modal stylesheets. Light, Dark, and System are represented by explicit theme variables and `prefers-color-scheme` rules; native title-bar/menu rendering remains Windows controlled.
- **Concrete Add Column defect:** its DOM insertion sequence placed Browser Profile label/control between the Website URL label and input. The URL label therefore did not immediately describe the next field. The form now builds sequentially: starting point; Website URL and input; column title and input; browser profile and select.
- Profile rows were marked as ARIA listbox options but implemented as independent buttons without listbox arrow-key behavior. They now remain ordinary tab-operable buttons with `aria-pressed` selection state inside a named group.
- Escape previously closed the entire workspace manager even when its nested delete confirmation was active. Escape now cancels only that confirmation and returns focus to the Delete trigger; another Escape closes the owned dialog.
- Existing compact shell dimensions, icons, blue palette, control feedback, tooltips, and native menu architecture were already consistent with the approved direction. No unnecessary chrome changes were made.
- Existing owned dialog dimensions left excess vertical space for several forms. Initial logical sizes are now Add Column 520×520, Workspaces 560×460, Profiles 560×520, Settings 480×390; Edit Column remains 520×340. Dialog content remains scrollable to preserve access when scaling or text size increases. Actual host fit at supported DPIs remains pending.

## Implemented refinements

- Reordered Add Column controls so every form label directly precedes its associated input/select; retained IDs and existing Rust validation.
- Changed profile choices to standard buttons with a selected state suitable for keyboard and assistive technology.
- Made Escape on the destructive confirmation cancel that confirmation first and restore focus to the trigger.
- Reduced initial height for Add Column, Workspace Manager, Profile Manager, and Settings based on their source content; kept the Edit Column reference unchanged.
- Preserved existing themes, blue accent, OS-native menu styling, owner window/dialog lifecycle, shell-only permissions, and fixed workspace geometry.

## Validation

| Area | Result | Evidence / limitation |
|---|---|---|
| Five-dialog markup/style/source audit | PASS — source | Reviewed Add Column, Edit Column, Workspaces, Profiles and Settings documents, scripts, shared CSS and Rust window dimensions. |
| Add Column label/input order | PASS — source and regression | Six-case Node suite verifies the URL field precedes the profile controls and rejects the previous insertion approach. |
| Profile keyboard semantics and delete confirmation Escape | PASS — source and regression | Standard buttons announce `aria-pressed`; confirmation Escape restores trigger focus. Native focus behavior remains pending. |
| Theme implementation | PASS — source | Light/Dark/System color variables and OS preference rules exist in shared modal styles. Actual theme appearance remains PENDING host runtime. |
| Rust/application tests | PASS — automated | `cargo test --locked --offline`: 30 application tests plus 1 metrics utility test. |
| Web regression tests | PASS — automated | `node --test tests/web/native-ui-exclusive.test.cjs`: 6 passed. JS syntax, formatting and diff checks pass. |
| Disposable Windows launch | INCONCLUSIVE | One run of the disposable launcher created isolated config/profile/RSS-cache/diagnostics roots and started PID 34204. `sky.list_apps` exposed no Polydeck window; the shutdown lifecycle trace contained only startup, stdout/stderr was empty, and no process remained when checked. No modal/menu interactions or screenshots could be captured. No second speculative launch was attempted. The owner's persistent app/profile windows were not touched. |
| Light/Dark dialog screenshots | PENDING | No targetable disposable Polydeck surface was available. Owner screenshots containing personal site content were not reused. |
| DPI, native menus, modal opening/closing, focus restoration, geometry and shutdown | PENDING — runtime | Source review does not establish host behavior. F2.2C owner acceptance remains limited to the reported regression fix. |

## Build and bounded host check

The review executable is [polydeck-plus.exe](/D:/Projekte/Polydeck+/target/f2_3_review_build/release/polydeck-plus.exe), 14,291,968 bytes, SHA-256 `14186353F7BB3989893712B62E36A6FD8B91A0F5B31CF4CDEC0980D3B71909B3`. The build was produced with the pinned dependency lockfile and offline mode. The disposable agent launch command was:

```powershell
cargo run --release --locked --offline --target-dir target/f2_3_review_build --bin d6_1_runtime_launcher -- target/f2_3_review_build/release/polydeck-plus.exe --columns=1
```

This launcher creates test-only config and profile roots and does not override `LOCALAPPDATA`. It failed to expose the application in this environment. If the owner chooses to check the final build locally, the focused checks are: open Add Column and confirm Website URL is directly above its input; open Workspaces and press Delete then Escape to confirm the dialog stays open and focus returns to Delete; inspect each modal in Light and Dark themes; then close normally. Do not sign into accounts or use the personal profile for this check.

## Gate

The concrete form-order and keyboard-semantic issues are corrected and automated coverage passes. The current build compiles, but UI rendering, theme appearance, modal sizing at display scales, focus, menu interaction and lifecycle were not verified in a targetable native window. F2.3 is at the **owner review gate**; no F3 implementation is authorized by this package. Full Technical GO and Product GO remain outstanding.
