# Polydeck+

**Your web. In parallel.**

Polydeck+ is an open-source personal-use workspace browser for reading and browsing several original websites side by side. It is Windows-first, local-first, and built with Rust, Tauri and native Microsoft Edge WebView2 views.

This is a release-candidate project, not a final stable release. Website behavior and compatibility depend on each provider and may change.

## What it does

- Displays independent Bluesky, Reddit and generic website columns. Bluesky main feeds and lists, Reddit home feeds and communities are the primary workflows; custom Bluesky feeds remain pending owner validation.
- Shares or isolates persistent browser profiles according to each column's profile assignment.
- Saves workspaces, column order, titles, relative widths, selected column, theme and preferences in local JSON configuration.
- Supports column navigation, reordering, unequal widths, horizontal workspace scrolling, focus mode, native menus and owned dialogs.
- Offers optional network ad/tracker filtering and a narrowly constrained filter-list-driven CSS hiding mode. Both blocking preferences are off by default; effectiveness varies by site.
- Offers bounded, user-triggered Feed Rewind with four provisional intensity levels. This scrolls a column; it does not identify read posts or save a reading boundary.

RSS/Atom is disabled. Semantic reading-position restoration, Android, browser extensions, social APIs, scraping, cloud synchronization and dedicated publishing features are not included.

## Windows requirements and installation

The current candidate targets 64-bit Windows 11. It uses the Microsoft Edge WebView2 Evergreen Runtime; the runtime is separate from Polydeck+. The NSIS installer is configured to use Microsoft's WebView2 bootstrapper if needed, which requires access to Microsoft's runtime download service. A directly run executable requires a usable WebView2 Runtime to already be present. Microsoft documents the [WebView2 distribution options](https://learn.microsoft.com/microsoft-edge/webview2/concepts/distribution).

For the review build, use the included disposable fixture launcher from the repository root:

```powershell
.\scripts\run_f7_2_review.ps1
```

It starts the candidate with bundled synthetic pages and fresh configuration, profile, cache and diagnostics directories below ignored `target/f7_2_rc/review-runs/`. It does not change `LOCALAPPDATA` or access the normal Polydeck+ browser profiles. Close the review window normally. The launcher does not remove its run data automatically.

The direct executable is `target/f7_2_rc/release/polydeck-plus.exe`; the portable folder/archive with license notices is `target/f7_2_rc/portable/` and `target/f7_2_rc/PolydeckPlus-0.1.0-rc.1-win-x64.zip`. Do not use this default-mode executable for disposable review; ordinary product mode uses the local data paths below.

The candidate is unsigned. Windows may show its normal publisher/security warning. Do not bypass Windows protections. No public GitHub release or stable release tag has been created.

## Use and local data

Add a website column from its HTTP or HTTPS URL, choose a browser profile, then resize, reorder or focus columns to suit the workspace. Browser profiles are shared independently of workspaces; columns assigned to the same profile share that site's session. Existing site interactions remain available in the native WebViews.

Normal application data is stored under `%LOCALAPPDATA%\PolydeckPlus`:

- `config\workspaces.json` — workspaces, layout, theme and local preferences.
- `config\browser-profiles.json` — profile names and assignments.
- `phase-c\webview-data\` — WebView2 browser profiles, including website authentication/session data.
- `config\filter-lists\` — validated filter-list generations and update state.

Treat the WebView2 profile directory as sensitive: it contains browser session data. Never send it, upload it, or include it in bug reports. To back up local state, close Polydeck+ normally first and copy the relevant data directories to a private location. Keep application binaries separate from this data. Updates are not intended to overwrite these locations; uninstall behavior and upgrade migration have not yet received final clean-host acceptance. Do not assume a user-data directory is portable between devices.

No credentials, cookies or tokens are exported by the application. Local profile data remains under the user's control. The filter updater uses official EasyList sources over HTTPS and validates bounded list metadata, but upstream publisher signatures are not verified.

## Known limitations

- Ordinary workspaces support up to eight columns. The owner approved this personal-use capacity for RC.2; eight-view resource, lifecycle, persistence, DPI and full-release checks remain pending and are not represented as passed.
- The four-second cold-start median target remains unmet by the historical seven-sample result. Active CPU and equivalent Edge comparisons remain pending.
- Full shutdown/process-family, duplicate-instance runtime, migration, DPI/theme, session persistence, custom-feed and ordinary website-authentication checks remain open in the release ledger.
- Alt/Ctrl+wheel horizontal navigation is deferred; use the workspace scrollbar or Previous/Next controls.
- Expanded-shell menus are an accepted temporary PoC limitation. Some websites may not adapt well to narrow columns. Universal website compatibility is not claimed.
- Ad/tracker filtering can miss content or affect a site. Disable blocking or use a site exception to recover; no effectiveness guarantee is made.
- Feed Rewind supports root-document scrolling and does not promise nested-scroll-container support or persistent reading position.
- RSS, semantic reading position, and all Android/extension work remain deferred.

See [`docs/evidence/f7/F7_2_WINDOWS_RELEASE_CANDIDATE.md`](docs/evidence/f7/F7_2_WINDOWS_RELEASE_CANDIDATE.md) for the current evidence and open gates.

## Build and checks

Install a current stable Rust MSVC toolchain, the Visual Studio C++ build tools/Windows SDK required by Tauri, Node.js for frontend tests, and the platform tooling needed by Tauri's NSIS bundler. From the repository root:

```powershell
cargo fmt --all -- --check
cargo test --locked --offline
node --test tests/web/*.test.cjs
cargo build --release --locked --offline --target-dir target/f7_2_rc --bin polydeck-plus
cargo tauri build --bundles nsis
```

`scripts/build_f7_2_rc.ps1` rebuilds the direct executable and license-notice portable archive in the same ignored build directory. The installer command requires the matching Tauri CLI and Windows NSIS tooling.

The direct executable uses embedded local shell assets. The NSIS installer is per-user and uses the WebView2 download bootstrapper; it is not a bundled WebView2 runtime. For this repository's isolated review flow, use `scripts/run_f7_2_review.ps1` instead of launching the ordinary executable.

## Project and licensing

Polydeck+ is a personal open-source project. Third parties may fork and use it under the existing license without additional support or compatibility guarantees. It is not affiliated with Bluesky, Reddit, Microsoft, or other website providers.

Application code is licensed under [Apache License 2.0](LICENSE). See [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) and the bundled filter-list notice for third-party code and data licenses.
