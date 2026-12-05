# Phase C completion session evidence — 2026-12-05

## Environment and build checks

- Repository checkpoint: `b565bdc` (`spike: add async native view lifecycle controls`).
- Platform: Windows 11 desktop; native app executable from `target/debug/polydeck-plus.exe`.
- `cargo fmt -- --check`: **PASS**.
- `cargo test --locked`: **PASS**, 4 tests / 0 failures.
- `cargo check --locked`: **PASS**.
- `cargo build --locked`: **PASS** after the app was closed gracefully. The first attempt while the app was open returned Windows `ACCESS_DENIED` replacing `target/debug/polydeck-plus.exe`; the retry after closing succeeded.
- Incremental compilation emitted hard-link fallback warnings.

## Native application observation

The Polydeck+ spike opened with a local `https://tauri.localhost/` shell and four native fixture children. Accessibility inspection showed:

- SITE-A and SITE-B identify the shared profile; both displayed a passing shared localStorage marker result.
- SITE-C and SITE-D identify the isolated profile; both displayed a passing isolated localStorage marker result.
- All four site children displayed denial of all four registered shell commands.
- The parent shell exposed controls for 1/2/4 columns, site selection, close, restore, reorder, shell capability probe and external shell-navigation probe.

These are controlled local-fixture results. They do not prove external-origin behavior, authentication cookie persistence or OAuth compatibility.

## Runtime validation

The user cleared the Windows Security prompt and restored the application window. Runtime interactions then used fresh screenshot-mapped coordinates. The earlier PIN dialog followed an accessibility-index click without a screenshot mapping; that failed interaction was not repeated. No security settings were changed and no credentials or PIN were entered.

| Check | Result | Observed evidence / limits |
|---|---|---|
| Four simultaneous native children | **PASS** | A/B showed shared profile markers; C/D showed isolated profile markers; each child denied all four fixture shell-command probes. |
| Close and restore | **PASS, one cycle** | Closed A, selected B, restored A; A returned with its stable shared profile identifier. No deadlock occurred in this single cycle. |
| Reorder | **PASS, one operation** | Moved A to the first position; the visible order changed from B/C/D/A to A/B/C/D. |
| Narrow responsive layout | **PASS, limited** | Snapped to half width (<900 px); selected A was shown as the single child view. Multi-monitor DPI and repeated resizing are pending. |
| Child focus and keyboard | **PASS, limited** | Focused SITE-A's fixture input and sent `a`; the field value became `a`. Cross-view focus/shortcuts remain pending. |
| Popup | **PASS, controlled fixture** | `window.open` returned no window; CUA window inventory listed no popup window. Remote-origin popup behavior remains pending. |
| Permission | **PASS, controlled fixture** | Geolocation returned `User denied Geolocation`; no permission was granted. |
| Local-resource navigation | **PASS, controlled fixture** | Attempted `file:` navigation did not replace `site-probe.html`. |
| Shell external navigation | **PASS, local shell** | Existing external probe retained `https://tauri.localhost`. Remote website navigation in a child remains pending due DNS errors. |
| Bluesky and Reddit compatibility | **PENDING** | Earlier smoke attempts returned `ERR_NAME_NOT_RESOLVED`; no live page or authentication flow was reached. |
| Authentication cookies/OAuth | **PENDING** | Only controlled localStorage markers were verified; no login was performed. |
| Clean shutdown/orphan checks | **PASS, limited** | Closed the parent window normally; it disappeared from the CUA window inventory. Immediately afterward, `Get-Process polydeck-plus,msedgewebview2` returned no matching process. Repeated lifecycle orphan checks remain pending. |

Screenshots were rendered in the computer-use review session, but no screenshot file was exported under `docs/evidence/`. Repository screenshot artifacts remain **PENDING**.

## Reduced benchmark rerun

Executed `scripts/phase-c-benchmark.ps1 -SettledSeconds 10 -SampleSeconds 20` on the same Windows 11 host. The runner completed all three scenarios and updated [`phase-c-benchmark.csv`](phase-c-benchmark.csv):

- Polydeck+ four views: **invalid**, 0 qualifying processes / 0 MiB at sample time; launch/forwarding/exit cause not established.
- Edge ordinary-tab launch: 10 process-family entries / 226.5 MiB; actual tab count not independently verified.
- Edge four positioned-window launch: 30 process-family entries / 656.8 MiB; simultaneous visibility/geometry not independently verified.
- Process-tree attribution remains blocked; CPU, cold/warm startup, responsiveness, equivalent authentication state and stability were not measured.

No performance conclusion or threshold assessment is supported by this reduced rerun.

## Result classification

- **PASS:** locked formatting, unit tests, check/build; four fixture children; controlled shared/isolated storage markers; fixture shell-command denial; one close/restore cycle; reorder; narrow selected-view layout; child keyboard input; fixture popup/permission/local-file negatives; local shell external navigation guard; graceful shutdown and immediate process inventory.
- **FAIL:** no demonstrated architectural failure. The fresh Polydeck+ benchmark row is invalid, not a technical product failure.
- **PENDING:** repeated lifecycle/orphan checks; external-origin privilege denial; Bluesky/Reddit live compatibility and authentication; cookie/OAuth persistence; valid Edge comparison, CPU/responsiveness and stability; repository screenshot files.

See [`../PHASE_C_PROGRESS.md`](../PHASE_C_PROGRESS.md) for the overall Technical GO/NO-GO gate and [`../PHASE_C_BENCHMARK.md`](../PHASE_C_BENCHMARK.md) for the limitations of existing benchmark snapshots.
