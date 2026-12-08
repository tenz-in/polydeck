# F6.2C — Feed Rewind Production Integration

**Status:** Integrated synthetic review build; owner review pending
**Baseline:** `55fc2e3`
**Scope:** Windows desktop, disposable review configuration, bundled synthetic pages only

## Outcome

Feed Rewind is integrated into the production application code path, but the runtime review described here used only local synthetic fixtures. The native column menu starts the bounded Rust-owned operation, the fixed WebView2 isolated-world function scrolls the selected column, and the native overlay stays over that column until completion or cancellation. This is implementation and agent-runtime evidence, not owner acceptance, external-site compatibility, Product GO, or Full Technical GO.

The owner-reported F6.2B result is recorded as functional acceptance of the isolated-world scrolling prototype (“works wonderfully”). It does not constitute acceptance of this combined F6.2C integration or the remaining technical runtime criteria.

## Implementation

- Added Soft, Medium, Strong, and Extreme commands to the existing native column menu. Configured targets remain 5, 15, 30, and 60 viewport heights.
- Registered only the specific `start_feed_rewind` and `cancel_feed_rewind` commands in the shell command manifest and shell capability. The remote website capability was not expanded.
- Kept scrolling fixed and host-generated. Rust owns the target column, operation ID, navigation generation, distance, timing, call budget, and cancellation state. The operation uses individual bounded DevTools calls in an isolated execution world. It exposes no general JavaScript evaluation command to the shell or websites.
- Kept one controller-wide callback lease. A timeout after dispatch does not release the lease; ownership remains until the native callback completes. This prevents later operations from overlapping an unresolved request. A missing callback fails closed and blocks further Rewind work.
- Reused the owned, non-activating native overlay from the F6.2B spike. It covers only the selected native view and presents the supplied clock, intensity, and Cancel action without taking focus. No overlay control is injected into websites.
- Cancellation is connected to the overlay button, native column menu, Escape observation, navigation/reload, target removal or hiding, profile/workspace changes, and application shutdown. Only overlay-button cancellation and neighboring-column interaction were directly exercised in this integrated run; other cancellation paths remain pending runtime confirmation.
- Diagnostics contain operation IDs, column ordinals, validated intensity, generation, viewport and scroll distances, call counts, timing, and outcome. They do not record URLs, page text, credentials, cookies, tokens, or profile names.

## Synthetic runtime evidence

Run ID: `e93f7f48ae2f4e55ab43de9bf15b4b82`
Process ID: `30096`
Review executable: `target/f6_2c_production/release/polydeck-plus.exe`
Effective configuration, profile, RSS-cache, and diagnostics roots were unique disposable directories under that run directory. Two local fixture WebViews were used. No authenticated profile or external website was opened.

The review window rendered two independent fixtures. The native menu and its Rewind submenu displayed all four levels, and each selection operated on the intended column. The target-only native overlay rendered above its website surface. The other column remained visible and independently usable. While the second column was rewinding, the first was clicked and returned to its top independently. The overlay disappeared after completion and cancellation.

| Operation | Target | Requested | Calls | Observed movement | Result |
|---|---:|---:|---:|---:|---|
| Extreme | 1 | 60 × 672 = 40,320 CSS px | 14 | 8,880.8 CSS px | End of fixture content |
| Strong | 1 | 30 × 672 = 20,160 CSS px | 14 | 8,880.8 CSS px | End of fixture content |
| Strong, cancelled with overlay button | 1 | 30 × 672 CSS px | 2 | 1,344 CSS px | Cancelled; overlay removed |
| Soft | 2 | 5 × 672 = 3,360 CSS px | 5 | 3,360 CSS px | Completed requested distance |
| Medium | 2 | 15 × 672 = 10,080 CSS px | 14 | 8,880.8 CSS px | End of fixture content |
| Strong | 2 | 30 × 672 = 20,160 CSS px | 14 | 8,880.8 CSS px | End of fixture content |
| Extreme | 2 | 60 × 672 = 40,320 CSS px | 14 | 8,880.8 CSS px | End of fixture content |

Each step requested 672 CSS pixels with a bounded loading pause. The fixture's maximum root scroll was 8,880.8 CSS pixels, so Medium, Strong, and Extreme stopped at the same end boundary; this does not indicate incorrect intensity mapping. Soft reached its requested fixture distance exactly. The integrated synthetic fixture verifies root-document scrolling, not nested scrollers or live-site loading behavior.

The application was closed normally after the run. The launcher reported exit code `0`; its lifecycle log recorded `window-close-requested`, `exit-requested`, and `run-exit`. This is a normal-exit observation for this two-view disposable run only; it does not close the outstanding WebView2 process-family or shutdown-latency criteria.

### Fixture correction during validation

The first integrated run launched and selected the native menu action, but the local fixture's shared `overflow:hidden` styling left its root document without a scroll range. Rewind safely returned end-of-content with zero movement. The issue was isolated to the bundled review fixture, not an external site or production webpage. The fixture now enables root-document scrolling only in disposable review mode. The corrected run above demonstrated movement and cancellation. No external website styles or scripts were changed.

## Security and scope

- No live Bluesky, Reddit, or other external website was opened.
- No personal browser profile, workspace, credential, cookie, token, or session data was accessed or changed.
- No post identification, page-content extraction, reading-history storage, social API, global input hook, or access-control bypass was added.
- Only narrowly named Rewind start/cancel commands were added to the shell capability. The bundled remote fixture's attempted privileged shell invocations were denied; no capability was added to remote website WebViews.
- Existing ad-blocking behavior was not changed. No new dependency package was added; the pinned `windows-sys` version gained the native overlay feature set.

## Verification

- `cargo fmt --all -- --check`: **PASS**.
- `cargo test --offline`: **65 passed, 0 failed**.
- `node --test tests/web/*.test.cjs`: **13 passed, 0 failed**, including command-manifest/capability coverage.
- Release build: **PASS** with the pinned offline dependency graph. Two existing dead-code warnings remain for `workspace::Config::validate` and `workspace::load`.
- Disposable Windows release runtime: **PASS for the observed synthetic menu → scroll → overlay → cancellation/completion → normal-close path**.
- No personal or authenticated-content screenshots were published. Runtime log evidence is sanitized and numeric; raw run data remains in ignored `target/` output.

## Acceptance status

**PASS — agent-verified:** four native menu intensity actions; fixed bounded isolated-world root scrolling in two synthetic native views; target-column overlay rendering; actual Soft movement; correct end-of-content stopping at stronger levels; overlay-button cancellation; neighboring-column interaction; overlay removal; and normal application exit in the disposable run.

**PASS — prior owner functional observation:** the owner reports that the F6.2B isolated-world scrolling prototype works wonderfully. This is separate from the agent's integrated run.

**PENDING:** owner review of the combined integration; public unauthenticated Bluesky/Reddit compatibility; native-menu Cancel, Escape, navigation/reload, workspace/profile-change, target-close, and shutdown cancellation at runtime; active geometry changes while the overlay is visible; display-scale and monitor-edge placement; reduced motion and GIF frame progression; unresolved callback shutdown and recovery; process-family cleanup attribution; nested document scrollers; and live-site performance/resource impact.

Synthetic integration does not establish overall technical acceptance. F3 semantic reading-position support remains deferred, and mandatory F7 release criteria remain in force.

## Build and disposable launch

Build the review executable from the repository root:

```powershell
cargo build --release --offline --target-dir target/f6_2c_production --bin polydeck-plus
```

Run the isolated synthetic review launcher:

```powershell
.\scripts\run_f6_2c_production_review.ps1
```

The launcher creates fresh disposable roots and starts two bundled synthetic columns. The release artifact is `target\f6_2c_production\release\polydeck-plus.exe`; use the launcher for isolated review. No default-profile direct launch was used for this evidence.
