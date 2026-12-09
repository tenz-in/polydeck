# F7.4 — Platform-Neutral Browser Profiles

**Baseline:** `2885ee1` — Polydeck+ `0.1.0-rc.2`
**Candidate:** `0.1.0-rc.3`
**Status:** Prepared for owner review. Full Technical GO and Product GO are not claimed.

## Decision and implementation

New installations now start with one protected, persistent **Default** browser profile. Bluesky, Reddit, generic websites and other supported website columns all use this profile by default. Any column can be assigned any available profile, so a profile is not tied to a site or domain.

The existing generic profile identifier (`generic`) is reused for Default. Its WebView2 profile identifier and storage mapping are unchanged. Existing `shared`, `isolated`, and custom profile identifiers are retained; the historical `Bluesky session` and `Reddit session` names can remain until the owner chooses to rename them. Rename changes only catalog metadata, not the identifier or browser-data location. Workspace column assignments and the configuration schema are unchanged.

An older installation can have workspace assignments but no saved `browser-profiles.json` because prior built-in entries were not always written to disk. On that path, startup now recovers any referenced legacy `shared`/`isolated` identities into the catalog. Referenced custom IDs receive a neutral `Recovered profile N` label when their metadata file is absent; the stable ID is retained. A fresh install with no prior workspace configuration still creates exactly one Default entry. Catalog initialization/migration happens only after the existing configuration/profile instance locks are held.

No browser profile directory is moved, copied, merged, cleared or deleted. No credentials, cookies, tokens or authentication data are read or exported. RSS remains disabled. Feed Rewind and ad/tracker blocking code were not changed.

## Evidence

| Check | Result | Evidence class |
|---|---|---|
| Fresh catalog has exactly one protected Default entry and persists it | PASS | Automated Rust test |
| Existing catalog renames `generic` to Default while preserving `shared`, `isolated`, and custom IDs/names | PASS | Automated Rust test |
| Missing catalog recovers identities referenced by an existing workspace file | PASS | Automated Rust test |
| Profile rename preserves its ID; Default cannot be renamed | PASS | Automated Rust test |
| All platform presets choose the neutral Default ID | PASS | Automated Rust test |
| Profile catalog is exposed by Rust state and UI labels are data-driven | PASS | Automated Rust + Node tests |
| Workspaces continue accepting legacy and custom profile identifiers | PASS | Automated Rust tests; schema unchanged |
| Ordinary capacity remains eight; four-column default and hard cap are unchanged | PASS | Automated regression tests; owner capacity observation below |
| Owner reports that ordinary workspaces support more than four columns | PASS | Owner-reported; not a new eight-column technical matrix |
| Multi-origin shared authentication and isolated-session runtime behavior | PENDING | Requires owner testing with ordinary site UI; no account data inspected |
| Restart persistence of authenticated Bluesky/Reddit sessions | PENDING | Existing Product GO requirement; not retested here |
| Fresh synthetic Windows UI run and legacy-catalog migration run | PASS | Agent Windows runtime with isolated disposable roots; normal close observed |
| Profile deletion and WebView2 data cleanup | PENDING / not implemented | No existing delete workflow or validated safe per-profile cleanup path |

## Verification run

Validation performed for this package:

- `cargo test --locked --offline`: **75 application tests and 2 metrics tests passed**; the diagnostic launcher target contains zero tests.
- `node --test tests/web/*.test.cjs`: **15/15 passed**.
- D5.1 isolated spike: **32 unit tests and 4 helper-process tests passed**.
- `cargo fmt --all -- --check`, `git diff --check`, PowerShell AST parsing, and JavaScript syntax checks: **PASS**.
- Release package: optimized `x86_64-pc-windows-msvc` build and portable archive generated; SHA-256 values are below.
- Fresh-profile runtime: four synthetic columns loaded in ordinary product mode with Default assigned to each column; Add Column showed Browser profile `Default`. The run was closed normally and the script verified the one-entry catalog plus unchanged workspace profile assignments.
- Legacy runtime: four synthetic columns loaded with pre-existing `shared`, `isolated`, `generic`, and custom profile identities. The UI showed `Bluesky session`, `Reddit session`, and `Default`; after normal close, the launcher verified the legacy labels, custom ID/name, Default label and unchanged assignments.
- A first fresh launcher attempt exposed a harness-only PowerShell single-item array expansion bug that wrote profile ID `g`; the application rejected that invalid disposable workspace and correctly used safe defaults. That run is discarded. The launcher now preserves the one-item ID and rejects workspace corruption or assignment changes. Both corrected final runs passed. This was not an application migration failure.

No ordinary user profile, workspace, or website was opened or modified. Review scripts use new roots under ignored `target/f7_4_rc3/review-runs`; they do not override `LOCALAPPDATA`.

## Owner review procedure

From the repository root, use one of these commands:

```powershell
.\scripts\run_f7_4_rc3_review.ps1 -InitialColumns 4
```

This pre-seeds a four-column synthetic workspace with one Default profile in fresh disposable config and WebView2 roots. To exercise migration from a legacy profile catalog and verify saved workspace assignments:

```powershell
.\scripts\run_f7_4_rc3_review.ps1 -InitialColumns 4 -LegacyProfileCatalog
```

The script checks the profile catalog and assignments after normal application close. All synthetic pages use the bundled local fixture. It does not sign in, open public websites or read real authentication data. Each invocation prints its unique disposable root; the owner may remove that specific review-run directory after confirming the app process has closed.

## RC.3 artifacts

| Artifact | Path | SHA-256 |
|---|---|---|
| Direct Windows x64 executable | `target/f7_4_rc3/release/polydeck-plus.exe` | `1DC600CDB5974664DA0B3BBF9CBF39431172A160A3D22AE2B47579E8AD7D8554` |
| Portable x64 ZIP with license notices | `target/f7_4_rc3/PolydeckPlus-0.1.0-rc.3-win-x64.zip` | `4AB350E7542A5EA4B40ABCE2EEC4255AAD1E2CA9D16103D9B1BC5E9AD546FF09` |

Build toolchain: Rust `1.99.1`, host `x86_64-pc-windows-msvc`. No Tauri CLI or NSIS compiler (`makensis`/`candle`) is available on PATH, so no installer was produced. This is an unsigned review candidate; no stable release or public GitHub release is created.

## Remaining release gates

This profile baseline does not close existing Windows release criteria. The original four-second cold-start target remains unmet; active CPU, Edge comparison, full WebView2 process-family shutdown, duplicate-instance runtime behavior, eight-view settled resource/geometry/DPI checks, live authentication persistence, and other items in the acceptance ledger remain open. F3 remains deferred; Android is not started.

Profile deletion is intentionally absent from this change. Removing metadata alone could leave a persistent WebView2 data directory behind, while deleting the directory without controller/profile-lock validation could destroy live session data. No metadata-only or data-destructive delete action is claimed.
