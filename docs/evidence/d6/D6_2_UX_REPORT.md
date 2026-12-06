# D6.2 — Visual and Interaction Refinement

**Starting commit:** `e83bb4d0784bb46095b29f307e3af7a62e14ea03`
**Status:** Implementation complete; normal-host visual/runtime review pending.
**Scope:** Shell-owned scrollbar treatment, Reddit narrow-width guidance, blue palette and icon assets, plus a documented future overflow interaction.

## Findings and changes

### Scrollbars

**PASS (implementation):** `web/style.css` gives shell-controlled scroll areas a thin track and a low-contrast thumb at rest, a clearer thumb while hovered/focused, and an accent thumb on direct hover. `web/rss-reader.css` applies the same treatment to the bundled reader surface. The styling uses CSS only and adds no dependency.

**Boundary:** third-party website WebViews intentionally remain independent of shell styling. Polydeck+ does not inject CSS or scripts into those sites, so their scrollbar appearance cannot be changed safely through this shell stylesheet. RSS remains gated off; its bundled reader styling has not received native runtime validation.

**PENDING:** inspect shell panel and reader thumb visibility, contrast, keyboard scrolling, and pointer dragging on a normal Windows host. CSS implementation is not a visual runtime pass.

### Reddit narrow-column rendering

The supplied 445 px raster shows Reddit's top navigation/brand, search, and share controls partly clipped or crowded. The capture does not establish the native WebView CSS viewport width, Windows display scale, browser zoom, or exact app-window bounds. The app computes child view bounds from the Windows client size converted to logical pixels using `scale_factor`; it sets no site zoom and injects no Reddit-specific code. The image alone therefore cannot prove whether the cause is Reddit's responsive layout, display scaling, or an app geometry defect. Root cause: **INCONCLUSIVE**.

**PASS (mitigation implemented):** when a Reddit URL receives less than about 520 logical px, the column overflow menu shows an app-owned note recommending a wider divider or Focus mode. The threshold is a provisional usability hint, not an enforced minimum; no forced width interferes with four-column layouts. It is not a claim that Reddit is fully usable at 520 px.

**PENDING:** compare the same URL at known logical viewport widths (approximately 400, 520, 640, and 800 px) and 100%/150% Windows scaling on the normal host. Confirm the native child bounds align with each column and note which Reddit controls recover. Do not complete sign-in, challenges, or other account actions as part of this visual check.

### Blue palette and icon

**PASS (implementation):** shell, settings popup, bundled reader links, active/selected states, focus rings and brand mark now share this restrained blue mapping:

| Token | Light | Dark | Use |
|---|---|---|---|
| Accent | `#2F6FDB` | `#91BAFF` | Focus rings, active divider, links and highlights |
| Strong action | `#2056B3` | `#2056A8` | Primary action background with white text |
| Selection wash | `#EAF2FF` | `#263B58` | Selected column, hover and active surfaces |

Calculated sRGB contrast ratios are 4.75:1 for Light accent against white, 6.90:1 for Light action blue with white text, 8.86:1 for Dark accent against the dark canvas, and 7.10:1 for Dark action blue with white text. These meet WCAG AA contrast thresholds for normal text in those pairings; actual rendered system-theme combinations still require host review.

Neutral surface, text, border and muted tokens remain unchanged. The app favicon and ICO use a blue tile with three white column marks. The main Tauri window receives the icon as 32×32 RGBA data without adding an image dependency.

**PENDING:** review actual title-bar, favicon, light/dark contrast and display-scale appearance on the normal Windows host. No current-build screenshot could be captured in the agent session.

### Future overflow interaction

**PASS (documented):** the roadmap records Alt+mouse wheel as an approved future behavior if a later scope expands beyond four columns or introduces horizontal workspace overflow. The current four-column model has no horizontal workspace scrolling, so this interaction is not implemented.

## Preserved D6.1 behavior

No D6.1 Rust navigation, popup, toolbar-recovery, or workspace logic was changed. The existing external-link policy, compact owned settings popup, persisted visibility preference, visible recovery control, `Ctrl+Shift+B`, and resize interaction remain in place. Regression checks below cover the current application source; runtime confirmation of those behaviors remains pending from D6.1.

## Validation

Automated checks on this commit:

- `cargo fmt --all -- --check`: **PASS**.
- `cargo test --locked --offline`: **PASS**, 19 application tests, 0 failures.
- `node --check web/app.js` and `node --check web/settings-popup.js`: **PASS**.
- `git diff --check`: **PASS**.
- `cargo build --release --locked --offline`: **PASS**. Current executable: `D:\Projekte\Polydeck+\target\release\polydeck-plus.exe` (13,824,000 bytes; built 2026-12-06 19:17:41 host local time).
- ICO header/PNG payload and 32×32 RGBA window-icon asset dimensions: **PASS** structural check.
- Native runtime appearance, Reddit width comparison, scrollbar hover/focus, and current-build screenshots: **PENDING**. The previous D6.1 disposable launch exited during shell child-WebView creation; there is no new diagnostic basis to repeat the launch in this environment.

Final statuses are recorded in the [D6 acceptance ledger](ACCEPTANCE_LEDGER.md): source-level scrollbar/palette/icon work and the Reddit width hint are implemented; screenshots and real host interaction are pending. The full D6 performance benchmark has not started. RSS remains disabled for ordinary use until its essential D6 runtime checks pass.

## Safe host-side visual check

From the repository root in PowerShell, use the disposable four-fixture launcher:

```powershell
cargo build --release --locked --offline
cargo run --release --bin d6_1_runtime_launcher
```

The launcher uses disposable configuration, browser-profile, cache, and diagnostics folders under `target/`, and does not override `LOCALAPPDATA`. In the launched app, inspect only local fixture columns while testing shell popup scrollbars, hover/focus feedback, toolbar recovery, divider dragging, app icon, and palette. For the Reddit width hint, add an unauthenticated Reddit URL in a disposable Website column; do not sign in or complete a security challenge. Capture only the shell and local fixtures for repository evidence. Then compare the Reddit view at the widths/scales listed above and record observations without capturing personal feeds.

The agent environment's earlier release process exited during shell child-WebView creation before a targetable window was available. This package does not repeat that blocked native launch without a new diagnostic path. No Windows security prompt or personal browser profile was accessed.
