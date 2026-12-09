# Windows 0.1.1 Console Window Hotfix

**Status:** Built and agent-verified on Windows, 2026-12-09. The hotfix preserves the existing 0.1.0 feature set.

## Change

The production `polydeck-plus` binary now uses Rust's standard `windows_subsystem = "windows"` crate attribute when `debug_assertions` are disabled. Debug builds omit the attribute and keep their console. The Cargo package and Tauri app versions are both 0.1.1. No dependency, launcher, runtime flag, application behavior, configuration format or browser-profile behavior was changed.

## Verification

- `cargo build --locked --offline --bin polydeck-plus` completed for debug. Its PE optional-header subsystem is `3` (Windows CUI/console).
- `scripts/build_windows_0_1_1.ps1` completed the locked offline release build and created the portable ZIP. The release PE subsystem is `2` (Windows GUI); Windows version resources report file and product version 0.1.1.
- The release executable launched with a live `Polydeck+` top-level window. The launch used a fresh synthetic workspace and disposable config, WebView profile, RSS cache and diagnostics roots under `target/windows_0_1_1/review-runs/`; normal user data and browser profiles were not used or modified.
- The ZIP contents were inspected and include the executable, release notes, installation/data guidance, license and third-party notices.
- `git diff --check` passed.

## Local artifacts

Artifacts are built locally under the ignored `target/windows_0_1_1/` directory; they are not committed or published as a GitHub release.

| Artifact | Size | SHA-256 |
|---|---:|---|
| `release/polydeck-plus.exe` | 20,739,584 bytes | `a9f0f355c86e7d6d0aa6e6ba88b074544fe35ecedca89c1e193e92176c5d3ba3` |
| `PolydeckPlus-0.1.1-win-x64.zip` | 7,316,418 bytes | `ffb320d546ddb31fb6a3e0cb32b8d1abf4af02f77b4b3477d1b7659035d62593` |

Outstanding Windows release acceptance criteria remain as documented in [F7.5 final acceptance](F7_5_WINDOWS_FINAL_ACCEPTANCE.md); this subsystem hotfix does not change those results.
