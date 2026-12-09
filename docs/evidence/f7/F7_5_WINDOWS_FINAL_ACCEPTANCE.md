# F7.5 — Windows Final Acceptance and Release Preparation

**Date:** 2026-12-09
**Baseline:** `b4b272b` — Polydeck+ 0.1.0-rc.3
**Owner decision:** RC.3 successfully tested and explicitly approved; Windows feature set frozen for the initial release.
**Scope:** Final evidence consolidation, local `0.1.0` package preparation, supported installer-tool attempt, Android handoff documentation. No new feature implementation.

## Decision summary

The owner has functionally accepted RC.3. This is meaningful evidence that the approved feature set works for the owner’s Windows use, but it does not independently pass every technical criterion or every product acceptance row. No criterion is waived here.

The local package is versioned `0.1.0` for final preparation only. No public GitHub release or stable tag is authorized or created. Full Technical GO and Product GO remain outstanding. A directly runnable portable distribution is the practical personal-use path while the original release gates remain visible. Installation, upgrade, rollback and uninstall are not represented as validated unless an isolated install test is explicitly recorded below.

## Evidence classes

- **Owner-accepted:** the owner reports testing and approves RC.3 as a working product feature set.
- **Owner-verified:** a specific owner-observed behavior is recorded in the historical ledgers; this report does not broaden it.
- **Agent Windows runtime:** actual Windows execution with disposable fixtures/roots.
- **Automated:** unit, integration, script or artifact checks.
- **Pending / inconclusive:** no valid evidence or an unresolved result. Missing agent-side evidence is not evidence of an application defect.

## Consolidated technical gates

The original thresholds in [Windows release acceptance criteria](../../WINDOWS_RELEASE_ACCEPTANCE_CRITERIA.md) remain authoritative.

| Gate | Current status | Consolidated evidence and limitation |
|---|---|---|
| T-01 Cold startup, median ≤4,000 ms across 10 valid launches | **NOT MET** | Available historical 7-sample median is 8,619 ms (7/10 valid). Do not recalculate, relax or replace it with a one-off startup sample. Further startup optimization is an owner-approved deferral for this initial personal-use feature set, but the release threshold remains open. |
| T-02 Four-view idle private working set ≤1,200,000,000 B after settling | **PASS — historical validated result** | Recorded private working set was 212,938,752 B. The metric and measurement limitations remain in the source evidence; it is not an eight-view result. |
| T-03 Active CPU mean ≤35% over the final five minutes of a 15-minute four-view workload | **PENDING** | Earlier static/exploratory or short attempts do not satisfy the prescribed workload. |
| T-04 Equivalent Microsoft Edge comparison | **PENDING** | Must include ordinary Edge tabs and simultaneously visible Edge windows under equivalent content/authentication and duration. No comparative conclusion is claimed. |
| T-05 Normal shutdown / process-family cleanup by 30 seconds | **INCONCLUSIVE** | One warm observation exceeded 30 seconds and its natural exit time was not captured; other individual exits were quick. Terminated queryable handles must not be counted as active. No confirmed critical lifecycle defect was found in this final consolidation, but the gate is not passed. |
| T-06 Duplicate-instance/profile conflict runtime | **PENDING** | Named-mutex code and unit evidence exist; competing-instance runtime behavior with disposable shared roots is not closed. |
| T-07 External-content capability isolation | **PARTIAL** | Shell-only architecture, command manifest/capability audit and established negative tests are retained. Remaining release runtime cases, including all external-origin combinations in the original matrix, stay pending. Remote content remains without privileged shell/file/application-command access by design. |
| T-08 Workspace configuration integrity and compatibility | **PARTIAL** | Serialization/validation/recovery and RC.3 profile-catalog migration tests pass; fresh/legacy synthetic Windows runs passed. The complete release migration, recovery and persistence matrix remains pending. |
| T-09 Long-running stability | **PARTIAL** | Previously accepted two-hour fixture soak is retained for its tested build. A release-candidate soak and all required close/process observations are pending. |
| T-10 Dependency/security advisory and licensing review | **PARTIAL / PENDING FRESH AUDIT** | Cached RustSec scan covered 446 locked crates with no vulnerability advisory and one unmaintained `chrono` 0.4.45 warning (`RUSTSEC-2026-0543`); database timestamp 2026-12-05. A fresh database audit remains pending. Apache-2.0 and third-party notice files are included in the portable package. |
| T-11 Ordinary eight-column workspace | **PARTIAL — owner functional acceptance plus synthetic evidence** | Owner approved eight-column ordinary capacity; agent synthetic checks loaded/restored eight columns and exercised horizontal movement/duplication/deletion. The complete eight-view geometry, persistence, DPI, resource, stability and process-family matrix remains pending. Existing four-view thresholds are not replaced by exploratory eight-view measurements. |

### Security and data-protection review

- Normal website data remains in isolated WebView2 profiles under `%LOCALAPPDATA%\PolydeckPlus\phase-c\webview-data`; workspace configuration stays in local versioned JSON. RC.3 preserves legacy profile IDs and WebView2 storage mappings and uses one protected Default profile for a fresh catalog.
- The review did not open, inspect, export, copy, reset or overwrite personal browser profiles, credentials, cookies, or tokens. No owner personal feed screenshots are included.
- External WebViews remain unprivileged. Only bundled local shell/dialog surfaces receive scoped Tauri commands. The existing command-manifest/capability audit is retained; final release runtime cases in T-07 are still pending.
- No new critical defect was demonstrated during this documentation/package review. This is not a claim that every security criterion passed.
- Workspace JSON may contain URLs and names and should be handled privately. Browser profiles are sensitive session data and are not included in the ZIP or repository.
- Filter-list updater and CSS filtering constraints, provenance limitations, generation gating, parser/security review items and missing fresh audit remain as recorded in F5/F7 evidence; filter-list publisher signatures are not claimed.

## Owner-accepted product functionality

The owner explicitly reports successful RC.3 testing and approves it. Record `F7.5-OWNER-01` as **PASS — owner-reported functional acceptance at the RC.3 feature-set level**. This does not make untested individual rows pass.

Existing specific owner evidence remains: Bluesky main feed and list, Reddit home feed and subreddit, column reordering, profile creation/switching, four live website columns, resize and unequal-width persistence, external links, workspace management, integrated Feed Rewind, ad-filter manual update/Reddit observation, and ordinary eight-column capacity. See the dated package reports and ledgers for each evidence class.

| Product gate | Status | Remaining scope |
|---|---|---|
| P-01 Bluesky main, lists and custom feeds | **PARTIAL** | Main feed and list are owner-verified; custom-feed usability remains pending. |
| P-02 Reddit home and communities | **OWNER-VERIFIED for tested workflows** | Personal home and individual subreddit use were owner-verified. Do not infer universal website behavior. |
| P-03 Authenticated sessions across app restart | **PENDING** | Owner verification of Bluesky and Reddit login persistence remains required; no session data was inspected. |
| P-04 Ordinary website authentication persistence | **PENDING** | No safe ordinary-site login/restart result is present. |
| P-05 Workspace and column behavior | **PARTIAL / RC.3 owner-accepted overall** | Preserve all specific acceptance rows; not every eight-column, persistence, narrow-mode and focus-mode combination has separate evidence. |
| P-06 Daily-use UI | **OWNER-ACCEPTED at feature-set level; individual criteria pending** | Current expanded-shell menu behavior and accepted visual design are retained. Unverified keyboard, theme, DPI and recovery cases remain pending. |
| P-07 Reading-first/local-first scope | **PASS — design/source review; runtime release gates remain** | No backend, social API, scraping or dedicated publishing feature was added. Operational security and stability acceptance remain separate. |

## Accepted deferred functionality

The owner explicitly excludes the following from the initial Windows feature set. They remain backlog items and were not reopened here:

- F3 persistent semantic reading position.
- Alt/Ctrl+wheel horizontal navigation.
- Browser-profile deletion.
- Nested-container Feed Rewind.
- RSS/Atom (disabled in ordinary use).
- Further startup optimization.

## Distribution preparation

### Version and artifact policy

The manifest version has been advanced from `0.1.0-rc.3` to `0.1.0` for the local candidate artifacts. `default-run = "polydeck-plus"` was added so the Tauri CLI can resolve the application binary in this multi-binary package. No runtime code or application dependency changed. The feature set is unchanged. The application remains unsigned. Creating these files is not public release authorization.

Build script: [`scripts/build_f7_5_final.ps1`](../../../scripts/build_f7_5_final.ps1). It builds into ignored `target\f7_5_final`, packages a directly runnable EXE with Apache-2.0 and third-party notices, emits the ZIP, and writes SHA-256 values. Artifact paths and hashes are recorded after the build result is verified.

| Artifact | Status | Path / result |
|---|---|---|
| Windows x64 direct executable | **PASS — release build and metadata inspection** | `target\f7_5_final\release\polydeck-plus.exe`, 20,739,584 bytes; file/product version `0.1.0`, product `Polydeck+`, publisher metadata `Tenzin Trepp`. SHA-256: `84E236D2A02750A8134CC0CCDBD74C2AC5534325F19BD0213A562502CFCA504C`. |
| Direct-run ZIP with notices and user guidance | **PASS — archive inspection** | `target\f7_5_final\PolydeckPlus-0.1.0-win-x64.zip`, 7,317,448 bytes. Contains the executable, Apache license, third-party notices, MPL-2.0 and filter-list notices, release notes, and Windows installation/data guidance. SHA-256: `2BB2DDB37797424FB5C97E88B9F315D0D20D5A052BB806774236BBB4BA8EE7EE`. |
| SHA-256 manifest | **PASS** | `target\f7_5_final\SHA256SUMS.txt`; hashes above are reproduced there. |
| NSIS installer | **NOT BUILT — environment-blocked** | The pinned CLI reached bundle generation but could not download the matching NSIS tool bundle (details below). |
| Isolated install/upgrade/rollback/uninstall | **PENDING** | Not to be performed in the owner's normal application environment. |

### Supported tool installation attempt

- Official `tauri-cli` 2.13.0 was installed with `cargo install --version 2.13.0 --locked` into the ignored, repository-local `target\f7_5_tooling\cargo-home` directory. The version matches the pinned Tauri runtime. This is build tooling only and does not change the product dependency graph.
- `winget search/show` confirmed `NSIS.NSIS` version 3.13, publisher Nullsoft and Contributors, SourceForge URL, release date 2026-09-27, and an installer hash verified by winget.
- The per-user install with a target-local location reported “no applicable installer.” A machine-scope installation downloaded and hash-verified the official package and reported that installation started, but the command stopped returning output. No `makensis.exe` or installed NSIS package was found afterward; the owned command was cancelled. No Polydeck app was installed and no Windows security setting was changed.
- The final Tauri CLI command identified the app after adding `default-run = "polydeck-plus"`, compiled the release binary, then attempted to fetch `https://github.com/tauri-apps/binary-releases/releases/download/nsis-3.13/nsis-3.13.zip`. It failed with Windows DNS error 11001 (“host unknown”). No network workaround or security change was used. If NSIS remains unavailable, the direct-run executable and ZIP remain the practical local artifacts. Even if an installer can be built later, install/upgrade/uninstall stay pending until an isolated Windows installation environment is available.

### Local data and installation guidance

See [`docs/WINDOWS_INSTALLATION_AND_DATA.md`](../../WINDOWS_INSTALLATION_AND_DATA.md). It describes portable use, the existing `%LOCALAPPDATA%\PolydeckPlus` layout, a layout-only JSON backup, the sensitivity of WebView2 profile state, and the lack of an app updater. No automatic data export or cloud backup exists.

## Android handoff

[`docs/ANDROID_DEVELOPMENT_HANDOFF.md`](../../ANDROID_DEVELOPMENT_HANDOFF.md) records likely portable Rust models, Windows-specific native modules, reuse caveats for static frontend/filtering logic, and required Android WebView/storage implementations. It is architecture documentation only. No Android dependencies, build files, code or abstractions were introduced. Proposed approach is Windows-hosted emulator first, with physical-device testing later.

## Release and phase recommendation

- **Functional owner acceptance:** RC.3 accepted for personal Windows use.
- **Full Technical GO:** **NOT ACHIEVED**. T-01 is not met, and T-03/T-04/T-05/T-06/T-07 partial cases/T-08 complete matrix/T-09 RC soak/T-10 fresh audit/T-11 full matrix remain open.
- **Product GO:** **NOT ACHIEVED**. Bluesky custom feeds and restart authentication persistence plus ordinary website authentication and other product rows remain pending.
- **Personal use:** Recommend continued personal use of the owner-tested RC.3 feature set. The local 0.1.0 binary is a release-mode re-versioned build of that same code, but it was not separately launched because an ordinary run would access the owner's normal configuration and profiles. If the owner chooses to use it, keep a private configuration backup and do not treat it as a validated installer or public stable release.
- **Phase G:** Recommend a separate owner decision to begin emulator-first Android development while documenting the Windows residual risks. This does not substitute for or change the Windows Technical GO/Product GO rules. Android implementation remains unstarted by this package.
- **Public release:** Not recommended until the owner separately authorizes release and decides whether the pending Windows gates are required, explicitly accepted limitations, or must be closed. No criteria are silently waived here.

## Final verification record

- `cargo test --locked --offline`: **75 application tests + 2 metrics tests passed**; diagnostic launcher target contains 0 tests.
- `node --test tests/web/*.test.cjs`: **15/15 passed**.
- `cargo fmt --all -- --check`: **PASS**.
- PowerShell AST parsing for the new package script and `cargo metadata --locked --offline --no-deps`: **PASS**, package version resolves as `0.1.0`.
- `scripts/build_f7_5_final.ps1`: **PASS**, reproducible optimized x64 binary and portable ZIP produced in `target\f7_5_final`.
- Artifact inventory and PE metadata inspection: **PASS** for version, product, publisher, archive entries, and SHA-256 values above.
- Tauri NSIS bundling: **ATTEMPTED, BLOCKED** by DNS resolution while obtaining NSIS 3.13. The owner’s normal Polydeck app/profile environment was not used for installation or runtime tests.
- No personal profiles, workspace files, credentials, cookies, tokens or authenticated screenshots are part of the package.
- The repository commit and push are reported in the delivery summary. No public GitHub release or stable tag was created.
