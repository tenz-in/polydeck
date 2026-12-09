# G5.4 — Android Content Dark Mode

## Result

Implemented native website color-scheme propagation and optional Android WebView algorithmic darkening. A fresh debug APK built successfully. Runtime checks were agent-verified on both API 36 emulators; representative captures are linked below.

## Implementation

- Added Light and Dark Activity themes with matching `android:isLightTheme` values. The saved app appearance is applied before Activity creation; `uiMode` changes are handled live for System appearance.
- Added one persistent **Darken website content** checkbox under Appearance. It defaults to enabled.
- Uses AndroidX WebKit 1.17.1 feature detection for `ALGORITHMIC_DARKENING`, then `WebSettingsCompat.setAlgorithmicDarkeningAllowed()` on existing and newly created WebViews. It is enabled only while effective appearance is Dark and the preference is checked. Native website color-scheme handling remains active when algorithmic darkening is off.
- Theme changes update current WebViews in place. No WebView is recreated and no page is reloaded.
- Added two debug-only local fixtures for native color-scheme and light-only content checks.

## Runtime verification

| Check | Result |
| --- | --- |
| Clean `:app:clean :app:assembleDebug --rerun-tasks` | Passed; Rust x86_64 and arm64 filter libraries, Kotlin and APK were rebuilt. APK: `android/app/build/outputs/apk/debug/app-debug.apk` (17,507,231 bytes; SHA-256 `84C36FE0658DAA2DFAFADBC54BE7F1B649D977AC879A4A124308F995EE6629AA`). The fresh APK was installed and relaunched on the tablet with saved appearance and browser data preserved. |
| Phone, native `prefers-color-scheme` page | Passed in Light and Dark. The page's live `matchMedia` result changed with the app theme. |
| Phone, algorithmic darkening on/off | Passed. In Dark, the light-only fixture darkened with the option enabled and returned to light with it disabled. Existing page content updated immediately. |
| Phone, Light↔Dark and Android System night-mode changes | Passed without process restart; the live page and shell updated in place. |
| Cold launch and saved appearance | Passed. `System` and the checked preference restored. The saved fixture URL returned; its first capture at about five seconds was still loading, and it rendered normally on a later capture about ten seconds afterward. |
| Tablet, three visible columns | Passed. Native theme fixture and light-only `example.com` content rendered in Dark. Light→Dark→Light→Dark updates preserved the visible content and current page. No blank surfaces were seen in this run. |
| Public websites in Dark | Wikipedia, Bluesky and Reddit loaded. Text remained readable in the inspected captures. Bluesky was unauthenticated; no owner credentials were used. Reddit loaded its feed and images. |
| G5 smoke check | Ad/tracker settings dialog opened. Soft Feed Rewind on the Reddit column completed and returned its completion notification. |

The installed emulator WebView provider was `com.google.android.webview` 133.0.6943.137. The app reported `ALGORITHMIC_DARKENING` available at runtime.

The emulator reported “Windows Hypervisor Platform accelerator is operational.” The two AVDs are `Polydeck_Phone` and `Polydeck_Tablet`, both Android 36 Google APIs x86_64.

## Evidence

- [Phone native page — Light](phone-native-light.png), [Dark](phone-native-dark.png)
- [Phone light-only page — darkening enabled](phone-light-only-dark-enabled.png), [disabled](phone-light-only-dark-disabled.png)
- [Phone Dark→Light live transition](phone-dark-to-light.png)
- [Phone System appearance — dark](phone-system-dark.png), [light](phone-system-light.png)
- [Phone after cold launch](phone-cold-launch-later.png)
- [Tablet — Light](tablet-light.png), [Dark](tablet-dark.png)
- [Wikipedia](wikipedia-dark.png), [Bluesky](bluesky-dark.png), [Reddit](reddit-dark.png)

All images are emulator screenshots. They may contain normal public-site content; the public pages were viewed without signing into an account.

## Limitations and remaining checks

- Algorithmic darkening is WebView-provider dependent; unsupported providers leave the control visible and the app reports that automatic darkening is unavailable. The tested provider supports it.
- The browser engine's algorithm is not a Dark Reader equivalent. Some branded surfaces, embedded media and site-specific colors can remain light or differ from a website's own dark theme. Public-site checks were visual spot checks, not exhaustive compatibility testing.
- The G5 controls and a Soft Rewind completion were smoke-tested here. The full ad/tracker effectiveness suite and phone scroll-responsive navigation were not repeated for this theme-only change; their existing G5/G3.1 evidence remains applicable because those implementations were not changed.

No blocker remained for G5.4 at its original checkpoint. Windows 0.1.2 and Android G6 were completed later; see the [Windows report](../win_0_1_2/WINDOWS_0.1.2_CONTENT_DARK_MODE.md) and [G6 RC report](../g6/G6_ANDROID_RELEASE_CANDIDATE.md). Physical Android device testing is still pending.
