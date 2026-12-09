# Polydeck+ Windows 0.1.2

## Content Dark Mode

- Website color scheme now follows System, Light, or Dark through WebView2's native profile preference.
- The global **Darken website content** setting is enabled by default. In Dark mode it enables Chromium's native algorithmic darkening for pages without a native dark theme.
- The setting updates existing WebViews and applies to new WebViews across browser profiles. It does not reload pages or replace browser profiles.
- Older workspace configuration files default the option to enabled.

## Notes

Automatic darkening uses WebView2's Chromium DevTools Protocol `Emulation.setAutoDarkModeOverride` command. Its behavior is runtime-dependent; the current WebView2 runtime was checked with a bundled light-only fixture. No CSS inversion or external darkening engine is used.

See `WINDOWS_0.1.2_CONTENT_DARK_MODE.md` for verification and current limitations.
