# F6.3 — Feed Rewind Stabilization and Practical Acceptance

**Status:** Agent-side synthetic stabilization complete; owner review pending. No owner acceptance of the combined F6.2C/F6.3 production path is claimed.
**Baseline:** F6.2C, `ea648e2`
**Scope:** Windows desktop; bounded, user-started, one-column root-document scrolling; local fixtures for runtime work.

## Result

The integrated operation now handles dynamic loading and end-of-content more predictably, responds to cancellation during waits, reports unsupported root scrolling clearly, and keeps the native overlay visible only while work is active. The release application was exercised through its real native column menu and native overlay against disposable synthetic fixtures. The combined path is ready for owner review, subject to the pending items below.

The earlier F6.2B owner observation (“scrolling works wonderfully”) refers to the isolated-world scrolling prototype. It is retained as owner-reported evidence and is not treated as acceptance of this integrated build.

## Bounded changes

- Kept the fixed reviewed isolated-world scroll operation, Rust-owned operation/target/generation state, one outstanding callback lease, native Cancel action, and unprivileged external website capability boundary.
- Kept the four configured distances: Soft 5, Medium 15, Strong 30, Extreme 60 viewport heights.
- Raised the call ceiling from 60 to 64 to allow bounded boundary probes in addition to the maximum requested distance. The operation remains limited to 35 seconds; the native overlay watchdog is 40 seconds to leave scheduling and one bounded callback margin.
- Replaced uninterruptible loading sleeps with short cancellation/generation checks at intervals no longer than 40 ms.
- At a partial end movement, wait 900 ms for ordinary page loading and retry. Two consecutive zero-movement probes then stop safely as `end-of-content`; zero movement from the initial position reports `unsupported-root-scroll`. No nested DOM search or element selection is performed.
- Synchronized overlay frame timing to the bundled GIF's 30 ms average frame duration. No progress percentage is displayed.
- Added explicit user-facing status for unsupported root scrolling and the existing safe operation limits.
- Added an opt-in command-line-only fixture mode for local review pages (static, dynamic, nested). The mode marker is added only to bundled review fixtures; remote webpage documents do not receive it. No production dependency, site integration, capability, or generic script-execution path was added.

## Runtime evidence

All live runs used the release executable and fresh disposable roots created by [`run_f6_3_practical_review.ps1`](../../../scripts/run_f6_3_practical_review.ps1). Each window had two editable native WebViews on the bundled local fixture. The fixture visibly identified dynamic or nested mode. No authenticated or existing browser profile was used.

| Scenario | Observed result | Classification |
|---|---|---|
| Soft, static | 5 calls, 3,360 CSS px, completed in 833 ms | PASS — agent Windows runtime |
| Medium, dynamic fixture | 16 calls, 10,080 CSS px, completed in 3,748 ms | PASS — agent Windows runtime |
| Strong, dynamic fixture | Passed the prior static boundary, continued through appended synthetic content to 13,423.2 CSS px, then stopped at content end in 7,249 ms | PASS — dynamic/end behavior; agent Windows runtime |
| Extreme, static, starting after Soft | Stopped at the available page boundary after moving 5,520.8 CSS px in 11 calls; overlay removed in 3,398 ms | PASS — bounded end behavior; agent Windows runtime |
| Extreme, dynamic | Native Cancel button was hit; operation ended cancelled after 20 calls and 12,496 CSS px; overlay disappeared | PASS — cancellation path; measured elapsed is operation total, not isolated cancel latency |
| Nested-only scroll container | Root scrolling returned zero twice; operation stopped with `unsupported-root-scroll`, 0 CSS px, and a clear status message | PASS — safe unsupported behavior; agent Windows runtime |
| Repeated operations and relaunches | Multiple levels were run in the same process and across fresh disposable runs without a stuck overlay | PASS — representative repeat behavior |
| Overlay appearance | Only target content was dimmed; clock, intensity and Cancel were legible; adjacent column remained visible; no completion/cancel orphan was observed | PASS — visual observation; screenshots inspected in session but not archived |
| Normal app close | Owned window disappeared and launcher reported exit code 0; lifecycle trace reached normal exit | PASS — application-window lifecycle only |

Sanitized scalar evidence is in [`F6_3_RUNTIME_TRACE.txt`](F6_3_RUNTIME_TRACE.txt). The temporary run roots remain under ignored `target/`; they are not part of the evidence package. No public website content or account data is recorded.

## Code and regression checks

- `cargo test --offline`: 69 passed across the application and metrics targets; the launcher target contains no tests.
- `node --test tests/web/*.test.cjs`: 13 passed.
- `cargo build --release --offline --target-dir target/f6_3_review --bin polydeck-plus`: successful. Review executable: `target/f6_3_review/release/polydeck-plus.exe`.
- No dependency or lockfile changes.
- New Rust tests cover unsupported-root versus end-of-content classification, intensity/call-budget headroom, and cancellation responsiveness during a wait.
- Existing callback single-flight and fault-state tests remain in place.

## Pending or unverified

- **PENDING:** Public unauthenticated Reddit, Bluesky, news, and generic-site compatibility. During this session, the owned Edit Column modal was visible but the UI bridge could not route pointer input to its secondary WebView; it was closed without saving, and no site URL was loaded. This is a tool-interaction limitation, not evidence that site navigation or Rewind fails.
- **PENDING:** Owner review of this combined release build and overlay experience. The owner is unavailable, so no owner acceptance is inferred.
- **PENDING:** Quantified Cancel-click-to-stop latency; existing log duration starts at operation start.
- **PENDING:** Runtime verification of Escape cancellation, navigation/reload cancellation, target removal, workspace switch, active-operation shutdown, resize/reorder/horizontal movement while overlay is active, focus preservation, mixed-DPI/monitor-edge placement, and full WebView2 process-family cleanup.
- **PENDING:** Actual 64-call/35-second limit exhaustion and missing native callback recovery in an integrated runtime. Existing callback fault-injection tests and fail-closed single-flight policy remain valid but are not a substitute for these runtime cases.
- **PENDING:** Reduced-motion preference behavior and systematic GIF frame-duration verification.
- **PENDING:** Privacy-safe screenshots exported into the repository. Runtime screenshots were viewed in the live session only; no export mechanism was available in the UI bridge.
- **PENDING:** F7 startup, shutdown, performance, security, distribution, and product acceptance gates. No Full Technical GO or Product GO is claimed.

## Review recommendation

**F6.3: READY FOR OWNER REVIEW — conditional on the pending items remaining explicit.** Core synthetic scroll, dynamic loading, end behavior, overlay presentation, native cancellation, unsupported-container feedback, and normal application close worked in the bounded Windows fixture runs. The result does not authorize F7.1, close the release gates, or establish public-site compatibility. F3 remains deferred.

## Reproduction

From the repository root in PowerShell:

```powershell
.\scripts\run_f6_3_practical_review.ps1 -FixtureMode dynamic
```

The launcher creates a fresh disposable root under ignored `target/f6_3_review/runs/`, starts two editable local fixture columns, writes diagnostics under that run's `diagnostics` directory, and waits for normal application close. Use `-FixtureMode static` or `-FixtureMode nested` for the other local scenarios. Do not use the review launcher with personal browser profiles.
