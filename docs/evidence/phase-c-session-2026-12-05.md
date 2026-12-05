# Phase C completion session evidence — 2026-12-05

## Environment and build checks

- Repository checkpoint: `b565bdc` (`spike: add async native view lifecycle controls`).
- Platform: Windows 11 desktop; native app executable from `target/debug/polydeck-plus.exe`.
- `cargo fmt -- --check`: **PASS**.
- `cargo test --locked`: **PASS**, 4 tests / 0 failures.
- `cargo check --locked`: **PASS**.
- Build output contained incremental compilation cache hard-link fallback warnings; compilation completed successfully.

## Native application observation

The Polydeck+ spike opened with a local `https://tauri.localhost/` shell and four native fixture children. Accessibility inspection showed:

- SITE-A and SITE-B identify the shared profile; both displayed a passing shared localStorage marker result.
- SITE-C and SITE-D identify the isolated profile; both displayed a passing isolated localStorage marker result.
- All four site children displayed denial of all four registered shell commands.
- The parent shell exposed controls for 1/2/4 columns, site selection, close, restore, reorder, shell capability probe and external shell-navigation probe.

These are controlled local-fixture results. They do not prove external-origin behavior, authentication cookie persistence or OAuth compatibility.

## Blocked UI validation

Attempting native control activation caused Windows Security to display its local PIN verification prompt. The prompt was left untouched; no PIN was entered. Therefore close/restore/reorder runtime cycles, focus and keyboard input, resize/narrow-width transitions, and clean shutdown remain **PENDING**. Screenshots are visible in the task conversation, but an image file has not been exported to this evidence directory.

## Result classification

- **PASS:** locked formatting, unit tests and compile; four fixture children visible; controlled shared/isolated storage markers; controlled site-label command denial.
- **FAIL:** no technical failure was demonstrated in this session.
- **PENDING:** runtime lifecycle and responsive interaction; external-origin negatives; popup/permission/local-resource tests; Bluesky and Reddit; authentication persistence; comparative Edge performance and stability; repository screenshot artifacts.

See [`../PHASE_C_PROGRESS.md`](../PHASE_C_PROGRESS.md) for the overall Technical GO/NO-GO gate and [`../PHASE_C_BENCHMARK.md`](../PHASE_C_BENCHMARK.md) for the limitations of existing benchmark snapshots.
