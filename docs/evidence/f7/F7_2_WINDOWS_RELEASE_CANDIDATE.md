# F7.2 — Consolidated Windows Acceptance and Release Candidate

**Baseline:** `ecf3cd13dac137429e4f28bbb323765eff07bf50` (F7.1, clean canonical `main`)
**Candidate:** `0.1.0-rc.1`
**Decision:** **CONDITIONAL — OWNER REVIEW REQUIRED**
**Full Technical GO:** not achieved. **Product GO:** not achieved.

This package prepares an executable and directly runnable archive for owner review. It does not claim stable release readiness, change any acceptance threshold, install the application, or publish a GitHub release/tag. The ordinary product remains limited to four columns; eight columns remain an isolated review mode.

## Candidate artifacts

| Artifact | Location | SHA-256 | Notes |
|---|---|---|---|
| Direct-run Windows executable | `target/f7_2_rc/release/polydeck-plus.exe` | `516350AE80C755E055F0AC9DAC2AE4C79E629DAFB38F7A51F0BB285350453B8D` | Windows x64 MSVC, release profile, embedded local shell assets, unsigned. Requires an installed WebView2 Evergreen Runtime. |
| License-notice archive | `target/f7_2_rc/PolydeckPlus-0.1.0-rc.1-win-x64.zip` | `0C189A7C156BB1F7AB839A509DA0CC705EB778DE1A23713BC24174ABF7A662CF` | Contains the executable, Apache license, third-party notices, MPL-2.0 text and filter-list notice. It contains no profiles, workspaces, logs or browsing data. |
| Extracted archive contents | `target/f7_2_rc/portable/` | — | Direct-run folder distribution; user data is not portable with the application. |

PowerShell PE version inspection reports `Polydeck+`, `0.1.0-rc.1`, and publisher `Tenzin Trepp`. The embedded Windows manifest was read from the executable and contains the Windows Common Controls v6 dependency. It does **not** declare DPI awareness; scaling behavior remains pending runtime validation. Authenticode reports **NotSigned**. No signing service was introduced.

The installed WebView2 Runtime is separate from the application. The configured NSIS installer uses Tauri's `downloadBootstrapper` mode and per-user install mode; it would obtain the Microsoft Evergreen Runtime bootstrapper if needed, rather than bundle the runtime. See [Tauri Windows installer documentation](https://v2.tauri.app/distribute/windows-installer/), [Tauri bundle configuration](https://v2.tauri.app/reference/config/), and [Microsoft WebView2 distribution guidance](https://learn.microsoft.com/microsoft-edge/webview2/concepts/distribution). Windows 11 normally includes the Evergreen Runtime, but the target host must have a usable runtime.

### Installer status

The NSIS configuration is in `tauri.conf.json`, but an installer artifact could not be built in this environment. Tauri CLI 2.13.0 was not installed; installing it failed because `index.crates.io` did not resolve, and the pinned CLI was not present in the offline package cache. The CLI/bundler therefore did not run, and install, upgrade, rollback or uninstall behavior remains **PENDING**. No system installation was attempted.

## Build and review commands

From the repository root, rebuild the EXE and license-notice archive with:

```powershell
.\scripts\build_f7_2_rc.ps1
```

The single disposable runtime review command is:

```powershell
.\scripts\run_f7_2_review.ps1
```

It starts with two bundled synthetic columns and creates fresh configuration, WebView2-profile, RSS-cache and diagnostics roots under ignored `target/f7_2_rc/review-runs/run-*`. The application is in isolated review mode, can use its editable eight-column review path, and does not change `LOCALAPPDATA` or use the normal persistent profiles. The script retains run data after close. Use `-InitialColumns 8` only when a prefilled eight-column geometry check is desired.

Do not use the ordinary executable as the first disposable test: without review arguments it opens the normal local workspace and browser profiles. Do not install the candidate into the owner's regular environment as part of this handoff.

## Release preparation and data safety

The package changes are limited to RC metadata, Tauri bundle metadata, documentation and build/review scripts. No application behavior, dependency version or permission was changed. Cargo.lock reflects the new package version only; the locked runtime dependency versions are unchanged.

Normal user data continues to use explicit paths below `%LOCALAPPDATA%\PolydeckPlus`:

- `config\workspaces.json` and `config\browser-profiles.json`.
- `phase-c\webview-data\` for WebView2 browser profiles and website sessions.
- `config\filter-lists\` for validated list generations and update state.

The package identifier is now `in.tenz.polydeckplus`; the workspace and browser-profile paths above are not derived from that identifier. The actual profile roots and existing owner data were not opened or changed. Schema unit tests cover migration/recovery behavior, but a clean-host update/migration test was not run. Before making a private backup, close Polydeck+ normally and copy the configuration/profile folders to a private location. The WebView2 profile contains session data and must never be sent with a report. Data portability between devices and uninstall preservation have not been tested.

The executable's self-contained `--resolve` helper path was exercised with `localhost` only: the hidden helper returned `::1` and `127.0.0.1`, then exited normally. This proves that helper code is present in the candidate image; it does not validate public DNS, HTTPS fetching or filter updates. No external URL, account profile or authentication data was accessed.

## Integrated functionality evidence

Evidence below retains its original category. Earlier owner observations are not upgraded into broader release acceptance.

| Area | Status | Evidence and limits |
|---|---|---|
| Bluesky | Owner-confirmed partial | Main feed and list were owner-verified in live columns. Custom feeds and restart session persistence remain pending. |
| Reddit | Owner-confirmed partial | Personalized home feed and subreddit were owner-verified. Owner later reported no visible ads in a browsing session after enabling blocking; this is not a universal filtering claim. Login persistence remains pending. |
| Columns/workspaces | Owner-confirmed partial | Reorder, profile creation/switching, four simultaneous live columns, interactive resizing and unequal-width persistence were confirmed in earlier reviews. Horizontal scrolling was owner-accepted. Full workspace/restart, DPI and release runtime matrices remain pending. |
| UI | Owner-confirmed partial | The owner accepted the F2.2C regression recovery and F2.3 visual direction; the blue palette and resizing affordance were also accepted, and expanded-shell menus remain an accepted PoC limitation. F7.2 did not repeat owner interaction. Toolbar recovery, theme, scaling and modal behavior remain release checks. |
| Ad/tracker filtering | Owner-confirmed functional, technical gates open | Controlled WebView2 ad/tracker blocking and legitimate-resource allowance passed; manual list updates and last-known-good behavior have source/tests, and owner browsing reported Reddit free of visible ads. Automatic update runtime, live false-positive recovery, CSS parser validation, same-URL generation behavior and full callback/performance/lifecycle validation remain open. Filtering remains optional and default-off. |
| Feed Rewind | Synthetic/owner-reported evidence | The owner reported the isolated-world scroll prototype works well; integrated synthetic runs exercised four intensities, bounded scrolling, Cancel and overlay cleanup. Combined RC owner runtime, public-site behavior and several lifecycle/geometry cases remain pending. It supports root scrolling only, does not store read history, and is not semantic reading-position restoration. |
| RSS/Atom | Disabled | RSS add, refresh and article actions remain gated pending essential D6 security/lifecycle checks. It is not enabled for ordinary use and is not a release feature. |
| External-content boundary | Automated/source + historical runtime | Node regression tests verify registered Tauri commands against manifests/capabilities and narrow window assignments. Existing external-site WebViews receive no privileged shell command capability. Historical controlled isolation tests remain accepted; the full F7 release negative-test matrix was not repeated against this exact RC. |

## Consolidated technical and product gates

No historical criterion or threshold is relaxed.

| Gate | Current assessment |
|---|---|
| Cold start — median ≤4,000 ms across ten valid launches | **NOT MET historically:** seven valid samples had an 8,619 ms median. The separate 1,901 ms single four-view observation is not a cold-start median. F7.2 did not repeat the blocked launch series. |
| Four-view idle private working set — ≤1,200,000,000 B after 300 s settle | **PASS — prior release-mode sample:** 264,716,288 B peak, with 300 s settling and a 300 s sample interval. The older accepted 212,938,752 B result is retained. Exact F7.2 RC interactive workload was not measured. |
| Eight-view idle private working set | **Exploratory only:** 467,415,040 B peak after settling. There is no approved eight-view threshold. It does not raise ordinary capacity above four. |
| Idle CPU | **Exploratory only:** previous fixture samples averaged 0.0529% at four views and 0.2201% at eight. |
| Active CPU — mean ≤35% in final five minutes of 15-minute workload | **PENDING.** No valid representative interval. |
| Edge comparison | **PENDING.** No equivalent ordinary-tab and simultaneously-visible-window benchmark was run. |
| Normal shutdown/process cleanup | **INCONCLUSIVE overall:** one eight-view fixture run had all attributed process PID/creation-time pairs absent 1,716 ms after normal close. The four-view close action missed its harness deadline; the one/two/four view and profile matrix remains open. No unrelated WebView2/Edge process was terminated. |
| Duplicate instance/profile conflict | **Automated PASS; runtime PENDING.** Named-mutex path collision and independent-root tests pass. No simultaneous owner-host conflict test was run in F7.2. |
| Workspace validation/recovery | **Automated PASS; release migration/restart PENDING.** JSON round-trip, atomic writes, version migrations and corrupt-config preservation are covered in Rust tests. |
| Two-hour stability | Prior test remains accepted only for its tested build; **exact RC soak PENDING**. |
| Dependency audit | **PARTIAL:** 446 locked dependencies scanned against cached RustSec data dated 2026-12-05. No vulnerability advisory; `chrono 0.4.45` has the unmaintained advisory RUSTSEC-2026-0543 and no fixed release. Fresh database/index refresh was blocked by DNS and Cargo cache lock access. |
| Product GO | **NOT ACHIEVED.** Custom feeds, login persistence after restart, ordinary website authentication, and remaining daily-use acceptance are unverified. |

The audit also identifies two known cosmetic-filtering limitations from F5 evidence: selectors are constrained by conservative syntax checks rather than a full CSS parser, and identical-URL document generations are not distinguished by the prior Tauri page-load event path. These mechanisms only apply filter-list-derived fixed CSS and do not confer shell privileges; they remain explicit security/compatibility acceptance items, not silently passed criteria. Filter lists are fetched from official HTTPS sources but no upstream cryptographic publisher signature is verified. D6/F7 source and runtime evidence remains in the [acceptance ledger](../f4/ACCEPTANCE_LEDGER.md) and the [Windows release criteria](../../WINDOWS_RELEASE_ACCEPTANCE_CRITERIA.md).

## Automated checks run for F7.2

| Check | Result |
|---|---|
| `cargo test --locked --offline` | PASS — 69 application + 2 metrics tests. The diagnostic launcher binary contains zero tests. |
| `cargo test --manifest-path spikes/d5_1/Cargo.toml --offline` | PASS — 32 library tests and 4 DNS worker/process tests. |
| `node --test tests/web/*.test.cjs` | PASS — 13/13 command/capability/UI-state regressions. |
| `node --check` on `web/*.js` | PASS. |
| `cargo fmt --all -- --check` | PASS. |
| `cargo clippy --all-targets --locked --offline` | Exit 0 with non-fatal existing warnings; no broad lint cleanup was made in this release-preparation package. |
| PowerShell parser over `scripts/**/*.ps1` | PASS; no execution policy was changed or bypassed. |
| Cargo metadata / Tauri config / release build | PASS — locked offline release executable built with product metadata. |
| PE version and manifest inspection | PASS for product/version fields and embedded Common Controls v6 manifest; DPI declaration absent and DPI runtime remains pending. |
| ZIP content inspection | PASS — application and license notices only; no user/profile/config data. |
| Hidden local resolver-helper mode | PASS — localhost-only test, no public DNS/HTTPS request. |
| `git diff --check` | PASS. |

No live Bluesky/Reddit accounts, user profiles, credentials, cookies, tokens or personal screenshots were used. Agent-side interactive RC testing was not attempted because the prior UI bridge/runtime limitations remain; the safe disposable host procedure is supplied above.

## Open limitations and owner checklist

Before treating this as a supported Windows release, the owner should:

1. Run `.\scripts\run_f7_2_review.ps1` from the repository root, confirm the title/version, add/edit/duplicate/remove/reorder/resize and horizontally navigate fixture columns, use Rewind with Cancel, inspect filter settings without updating if not desired, then close normally.
2. Optionally verify an eight-column evaluation using `.\scripts\run_f7_2_review.ps1 -InitialColumns 8`; ordinary product mode stays at four columns.
3. In a later owner-approved ordinary-mode session, check existing workspaces/profile assignments and confirm Bluesky/Reddit sessions after a normal restart. Do not send credentials or profile files. Custom feed and ordinary-site authentication remain unverified.
4. Decide whether the unsigned RC is acceptable for personal testing. Windows may warn because there is no publisher signature. Do not bypass security controls.
5. Review installation choice after an NSIS build is available; clean install, upgrade, rollback and uninstall are not validated here.

Remaining release risks are the missed cold-start target, active CPU and Edge benchmarks, incomplete shutdown/duplicate-instance runtime matrix, no fresh advisory database refresh, incomplete settings/profile migration and owner tests, unknown clean-host installer/uninstall behavior, and unverified DPI/theme/session persistence. The NSIS installer was not built. There is no demonstrated critical security defect in the changes made for F7.2, but the outstanding Technical and Product acceptance gates remain mandatory.

## Recommendation

**CONDITIONAL — OWNER REVIEW REQUIRED.** The directly runnable RC and license-notice archive are ready for disposable Windows review. Review can proceed without recompilation using the one-command launcher. This recommendation is not Full Technical GO, Product GO, a waiver of release gates, or authorization to publish/install the candidate in the owner's normal environment.

No public GitHub release or stable release tag was created. The working changes are limited to package metadata, documentation and build/review scripts; the existing application behavior and security boundary were not expanded.
