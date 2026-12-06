# D6.1 — Owner Feedback UX Package

**Date:** 2026-12-06
**Status:** Implementation and source-level checks complete; native runtime review remains pending/inconclusive.
**Starting point:** `eb75b98`

## Summary

D6.1 implements the four requested UX changes: native external-link handling, compact settings, toolbar recovery, and a more discoverable divider. It also records the owner's D4 confirmation and keeps RSS disabled pending its essential D6 runtime checks. The package is ready for owner review, but runtime interaction could not be established safely in this agent session. No product or full technical GO is claimed.

## Owner-verified D4 results

The owner reports successful use on an ordinary Windows host:

- Bluesky main feed and list: **OWNER-VERIFIED PASS**.
- Reddit home feed and subreddit: **OWNER-VERIFIED PASS**.
- Column reordering: **OWNER-VERIFIED PASS**.
- Browser profile creation and switching: **OWNER-VERIFIED PASS**.
- Four simultaneous live website columns: **OWNER-VERIFIED PASS**.

Custom feeds, session persistence after restart, ordinary website authentication compatibility, and other unverified criteria remain **PENDING**. No personal-feed screenshots were copied or published.

## Priority UX changes

### External links

Website WebViews now attach a native WebView2 `NewWindowRequested` handler. It marks each new-window request handled, and only launches a credential-free HTTP(S) target through the Windows default-browser shell association when WebView2 marks the action user initiated. Unsafe schemes, privileged shell URLs, credential-bearing URLs, and unsolicited popups are denied. Same-tab navigation continues within the current column. No site script is injected, and no arbitrary remote process-launch command is exposed to the shell.

The behavior is covered by URL-policy unit tests. Actual WebView2 event ordering, ordinary external-link clicks, and login workflows involving `target="_blank"` are **PENDING** native host validation; this must be reviewed before treating the external-link experience as accepted.

### Compact settings

The expanded 470 px in-shell settings area has been removed. Settings now opens a compact, owned native popup near its trigger. It hosts a separate bundled document with no privileged shell capability. Navigation is limited to the exact local settings document and four allowlisted action routes; the shell accepts only theme and toolbar-visibility values. New windows and permissions are denied. Escape and focus loss request popup closure. The popup position is initially clamped to the current monitor work area.

The route/action policy has unit coverage. Visual placement, keyboard focus, Escape, movement/resizing, DPI transitions, and multi-monitor behavior are **PENDING** runtime checks.

### Toolbar recovery

Configuration schema v3 stores `toolbarVisible`; v1/v2 configurations migrate with controls visible. Hiding the toolbar leaves a visible 36 logical-pixel recovery strip and button. `Ctrl+Shift+B` restores the controls from the shell or a website WebView through a native WebView2 accelerator event. This action is local and does not grant the remote page a shell command.

Migration and command policy tests pass. Actual hide, restart, button recovery, and keyboard recovery remain **PENDING** native validation.

### Column resizing

The divider interaction target is 24 px, with a 4 px visible track, a visible ↔ grip, horizontal resize cursor, and hover/focus/drag feedback. During drag, Rust-authoritative native geometry is updated without writing the configuration each pointer move; the final width is persisted on pointer release. Existing minimum-width enforcement and equalize/double-click actions remain in place.

The implementation is present, but actual mouse dragging on every divider, smooth geometry, unequal-width persistence, and double-click interaction are **PENDING**. Source-level changes are not evidence of pointer usability.

## RSS availability

D5 is conditionally accepted for progression. RSS remains unavailable for ordinary use until essential D6 helper lifecycle and reader-isolation checks pass. The Add Column option is hidden; creation, refresh, article navigation, scheduled refresh, and cached payload delivery are gated. No RSS feature scope was added in this package. Essential RSS checks are retained in the D6 ledger.

## Test and build evidence

- `cargo fmt --all -- --check`: **PASS**.
- `cargo test --locked --offline`: **PASS**, 19 application tests; 0 failures. Two utility binaries contain no unit tests.
- `node --check web/app.js`: **PASS**.
- `node --check web/settings-popup.js`: **PASS**.
- `git diff --check`: **PASS**; Git emitted only working-tree line-ending conversion notices.
- Safe launcher configuration selection: **PASS**. It verifies the executable under repository `target/`, creates disposable config/profile/cache/diagnostic roots, supplies explicit test-root arguments, and does not override `LOCALAPPDATA`.
- Current release build: **PASS** — `cargo build --release --locked --offline` completed successfully. Executable: `D:\Projekte\Polydeck+\target\release\polydeck-plus.exe` (13,824,512 bytes, built 2026-12-06 19:03:55 host local time).
- Native release runtime and screenshots: **INCONCLUSIVE/PENDING**. A prior safe launch exited during bundled shell child-WebView creation before a release window could be interacted with. A pre-existing debug window was deliberately left untouched; Windows Security prompts and personal browser profiles were not accessed. Current-build screenshots therefore are unavailable.

No repeated native launch was attempted after the observed shell WebView creation failure because the cause was not diagnosable from the permitted host tools and another attempt had no specific new diagnostic basis.

The follow-on D6.2 visual/interaction refinements are recorded in [D6.2 UX report](D6_2_UX_REPORT.md); the D6.1 behaviors and runtime limitations remain in force.

## Decision and remaining work

D6.1 source implementation and automated regression checks are **PASS**. Native runtime criteria are **PENDING** or **INCONCLUSIVE**, as detailed in [the D6 acceptance ledger](ACCEPTANCE_LEDGER.md). There is no demonstrated failure of the product architecture, but there is also insufficient runtime evidence to mark the four UX requests complete.

The full D6 performance benchmark has not started. Full Technical GO and Product GO remain separate, outstanding gates. The next review should verify these interactions in an ordinary Windows host with the disposable launcher, then capture privacy-safe screenshots of only local fixture content. Do not use or capture personal feeds.
