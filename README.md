# Polydeck+

**Your web. In parallel.**

Polydeck+ is an open-source personal-use workspace browser for reading and browsing several original websites side by side. It is Windows-first, local-first, and built with Rust, Tauri and native Microsoft Edge WebView2 views.

The owner has approved the RC.3 feature set for personal Windows use. A locally versioned `0.1.0` package is being prepared; no public stable release or GitHub release has been issued. Website behavior and compatibility depend on each provider and may change.

## What it does

- Displays independent Bluesky, Reddit and generic website columns. Bluesky main feeds and lists, Reddit home feeds and communities are the primary workflows; custom Bluesky feeds remain pending owner validation.
- Starts fresh configurations with one persistent **Default** browser profile. Any profile can be shared across columns and websites; separate profiles provide independent browser contexts.
- Saves workspaces, column order, titles, relative widths, selected column, theme and preferences in local JSON configuration.
- Supports column navigation, reordering, unequal widths, horizontal workspace scrolling, focus mode, native menus and owned dialogs.
- Offers optional network ad/tracker filtering and a narrowly constrained filter-list-driven CSS hiding mode. Both blocking preferences are off by default; effectiveness varies by site.
- Offers bounded, user-triggered Feed Rewind with four provisional intensity levels. This scrolls a column; it does not identify read posts or save a reading boundary.

RSS/Atom is disabled. Semantic reading-position restoration, Android, browser extensions, social APIs, scraping, cloud synchronization and dedicated publishing features are not included.

## Windows requirements and installation

The local `0.1.0` package targets 64-bit Windows 11. It uses the Microsoft Edge WebView2 Evergreen Runtime; the runtime is separate from Polydeck+. A directly run executable requires a usable WebView2 Runtime to already be present. The configured NSIS installer uses Microsoft's WebView2 bootstrapper if one is produced; that requires access to Microsoft's runtime download service. Microsoft documents the [WebView2 distribution options](https://learn.microsoft.com/microsoft-edge/webview2/concepts/distribution).

For the review build, use the included disposable fixture launcher from the repository root:

```powershell
.\scripts\run_f7_4_rc3_review.ps1
```

It starts the candidate with bundled synthetic pages and fresh configuration, profile, cache and diagnostics directories below ignored `target/f7_4_rc3/review-runs/`. It does not change `LOCALAPPDATA` or access the normal Polydeck+ browser profiles. Close the review window normally. The launcher does not remove its run data automatically.

The final-preparation direct executable is `target/f7_5_final/release/polydeck-plus.exe`; the portable folder/archive with license notices is `target/f7_5_final/portable/` and `target/f7_5_final/PolydeckPlus-0.1.0-win-x64.zip`. For ordinary use, launch the executable directly with no test arguments. Do not use it to run disposable review fixtures.

The package is unsigned. Windows may show its normal publisher/security warning. Do not bypass Windows protections. The `0.1.0` files are local release-preparation artifacts only; no public GitHub release or stable release tag has been created.

## Use and local data

Add a website column from its HTTP or HTTPS URL, then resize, reorder or focus columns to suit the workspace. Fresh configurations start with one protected **Default** browser profile selected for new columns. Profiles are not tied to particular websites and can be shared across any columns; choose another profile to use a separate browser context. Existing site interactions remain available in the native WebViews.

Normal application data is stored under `%LOCALAPPDATA%\PolydeckPlus`:

- `config\workspaces.json` — workspaces, layout, theme and local preferences.
- `config\browser-profiles.json` — profile names and assignments.
- `phase-c\webview-data\` — WebView2 browser profiles, including website authentication/session data.
- `config\filter-lists\` — validated filter-list generations and update state.

Treat the WebView2 profile directory as sensitive: it contains browser session data. Never send it, upload it, or include it in bug reports. For a layout-only backup, close Polydeck+ normally and copy `config\workspaces.json` and `config\browser-profiles.json` to a private location; workspace URLs and names may be personal. The application has no supported profile export or cross-device profile migration. Do not copy or move WebView2 profile data as part of routine backup. Keep binaries separate from user data. The portable update procedure and data locations are documented in [`docs/WINDOWS_INSTALLATION_AND_DATA.md`](docs/WINDOWS_INSTALLATION_AND_DATA.md). No NSIS installer has passed clean-host install/upgrade/uninstall validation.

Existing profile IDs and WebView2 storage identities are preserved during the neutral-profile migration. If available, the existing `generic` profile is renamed `Default`; legacy `shared`, `isolated`, and custom profiles, their display names, and all column assignments remain intact. The migration changes profile catalog metadata only and never copies, merges, moves, resets or inspects browser profile data.

No credentials, cookies or tokens are exported by the application. Local profile data remains under the user's control. The filter updater uses official EasyList sources over HTTPS and validates bounded list metadata, but upstream publisher signatures are not verified.

## Known limitations

- Ordinary workspaces support up to eight columns. The owner approved this personal-use capacity; eight-view resource, lifecycle, persistence, DPI and full-release checks remain pending and are not represented as passed.
- The four-second cold-start median target remains unmet by the historical seven-sample result. Active CPU and equivalent Edge comparisons remain pending.
- Full shutdown/process-family, duplicate-instance runtime, clean-host upgrade migration, DPI/theme, session persistence, custom-feed and ordinary website-authentication checks remain open in the release ledger. The F7.4 synthetic profile-catalog migration itself passed on disposable roots.
- Alt/Ctrl+wheel horizontal navigation is deferred; use the workspace scrollbar or Previous/Next controls.
- Expanded-shell menus are an accepted temporary PoC limitation. Some websites may not adapt well to narrow columns. Universal website compatibility is not claimed.
- Ad/tracker filtering can miss content or affect a site. Disable blocking or use a site exception to recover; no effectiveness guarantee is made.
- Feed Rewind supports root-document scrolling and does not promise nested-scroll-container support or persistent reading position.
- RSS, semantic reading position, and all Android/extension work remain deferred.

See [`docs/evidence/f7/F7_5_WINDOWS_FINAL_ACCEPTANCE.md`](docs/evidence/f7/F7_5_WINDOWS_FINAL_ACCEPTANCE.md) for owner acceptance and outstanding release gates, and [`docs/evidence/f7/F7_4_NEUTRAL_BROWSER_PROFILES.md`](docs/evidence/f7/F7_4_NEUTRAL_BROWSER_PROFILES.md) for profile migration evidence.

## Build and checks

Install a current stable Rust MSVC toolchain, the Visual Studio C++ build tools/Windows SDK required by Tauri, Node.js for frontend tests, and the platform tooling needed by Tauri's NSIS bundler. From the repository root:

```powershell
cargo fmt --all -- --check
cargo test --locked --offline
node --test tests/web/*.test.cjs
.\scripts\build_f7_5_final.ps1
```

`scripts/build_f7_5_final.ps1` rebuilds the direct executable and license-notice portable archive in the ignored `target/f7_5_final` directory. The NSIS packaging path is attempted and its outcome is recorded in the final acceptance report. No application auto-updater is included.

The direct executable uses embedded local shell assets. If an NSIS installer is produced, its configured mode is per-user and uses the WebView2 download bootstrapper; it is not a bundled WebView2 runtime. The installer has not been validated in a clean isolated Windows installation environment. For this repository's isolated review flow only, use `scripts/run_f7_4_rc3_review.ps1` instead of launching the ordinary executable.

## Project and licensing

Polydeck+ is a personal open-source project. Third parties may fork and use it under the existing license without additional support or compatibility guarantees. It is not affiliated with Bluesky, Reddit, Microsoft, or other website providers.

Application code is licensed under [Apache License 2.0](LICENSE). See [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) and the bundled filter-list notice for third-party code and data licenses.
