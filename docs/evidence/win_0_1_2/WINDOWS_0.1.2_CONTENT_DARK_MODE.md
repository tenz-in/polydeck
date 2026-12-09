# Windows 0.1.2 — Content Dark Mode

## Implementation

- **Native website scheme:** WebView2 `CoreWebView2Profile.PreferredColorScheme` receives `Light`, `Dark`, or `Auto` for every active website profile. Auto follows Windows appearance.
- **Automatic darkening:** each website WebView receives Chromium's `Emulation.setAutoDarkModeOverride` CDP command. It is enabled only when the effective appearance is dark and **Darken website content** is on. Light mode explicitly disables the override.
- **Appearance setting:** the persistent global checkbox is enabled for new and existing configuration files. The description is “Automatically darken websites without native dark themes when Dark mode is active.”
- **Live updates:** theme and checkbox commands update existing WebView2 profile preferences and per-view CDP state. They do not navigate, recreate WebViews, or change profile identities. System appearance notifications reapply the current preference.
- No page CSS, script, inversion filter, third-party engine, or Android source change was introduced. The console-free release attribute remains in place.

## Verification

Evidence labels follow `AGENTS.md`.

- **Agent-verified runtime:** On the current WebView2 runtime, a bundled controlled page with a fixed white panel reported `prefers-color-scheme: dark` in Dark and `light` in Light. In Dark with the option enabled, Chromium rendered the white panel dark; with it disabled, the same panel stayed white. The app was relaunched between persisted configurations, and two columns in separate disposable profiles rendered the same selected scheme independently.
- **Agent-verified runtime:** With Windows Apps and System appearance both set to Dark, System rendered the test page dark and reported the dark media query. Light with darkening enabled kept the light-only panel white.
- **Agent-verified runtime:** the product settings dialog displayed the checked-by-default option and its requested description. The Computer Use runtime could not direct a checkbox click to the app-owned WebView2 modal, so a live GUI toggle between two modes was not completed. The code path applies its saved values directly to existing views without navigation.
- **Automated:** all 76 Windows application unit tests passed. A new compatibility test verifies that old configuration JSON defaults `darkenWebsiteContent` to true. `cargo fmt --all -- --check` and a release build passed.
- **Agent-verified runtime, limited:** public navigation attempts to Wikipedia, Bluesky, and Reddit displayed WebView2 DNS resolution errors on this machine. No authentication was used. Site-specific readability and image quality therefore remain unverified here.
- **Automated:** existing adblock, profile, workspace, and Feed Rewind tests passed; their implementation modules were not changed.

**Agent-verified runtime:** On the final packaged release, Chromium algorithmically darkened the controlled CSS swatches while the separate blue-and-white SVG mark remained colored and recognizable. The dark-mode fixture screenshot was displayed during review, but the Computer Use capture overlay was not targetable for saving a repository image. No screenshot image files are included in this release evidence.

## Runtime/API limitation

`PreferredColorScheme` is a documented WebView2 profile API. `Emulation.setAutoDarkModeOverride` is a Chromium DevTools Protocol command rather than a documented WebView2 appearance API. Its visible effect was verified with this machine's WebView2 runtime, but availability and appearance may vary with future Evergreen runtime updates. If a future runtime rejects the command, native website color scheme still works and automatic darkening will not be available on that runtime.

## Artifacts

- Release executable and portable archive: `target/windows_0_1_2/`
- SHA-256 values: [SHA256SUMS.txt](SHA256SUMS.txt)
- Release notes: [RELEASE_NOTES_0.1.2.md](RELEASE_NOTES_0.1.2.md)
