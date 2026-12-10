# Polydeck+

**Your web. In parallel.**

Polydeck+ is an open-source, local-first workspace browser for Windows and Android. Open your favorite websites in independent, configurable columns, organize them into workspaces, and read with minimal distractions.

Originally inspired by deck.blue, Polydeck+ has evolved into a general-purpose web dashboard. It displays the original websites rather than rebuilding them as dedicated social media clients.

**Content is king.** The interface stays compact so the web content gets the space.

## Features

- **Workspaces:** organize websites into separate, persistent layouts.
- **Independent columns:** custom titles, URLs, order and widths; up to eight columns per workspace.
- **Browser profiles:** share a persistent browser context across columns or use separate profiles for isolated cookies and sessions.
- **Adaptive layouts:** parallel columns on Windows and wide Android screens; a focused single-column view on narrow phone screens.
- **Minimal navigation:** compact menus and controls, with automatic navigation collapse and reveal while scrolling on Android phones.
- **Ad & tracker blocking:** optional independent controls, per-column overrides, origin exceptions and EasyList/EasyPrivacy updates.
- **Feed Rewind:** four levels of bounded, cancellable downward scrolling to help return to older content. It does not track read posts or restore a semantic reading position.
- **Appearance:** Light, Dark and System themes. Android and Windows use native website color schemes and optional Chromium algorithmic content darkening.
- **Local-first:** no Polydeck+ account, dedicated backend or mandatory cloud service.

Bluesky, Reddit, Wikipedia, news sites and other ordinary HTTP(S) websites can be opened directly. Website compatibility and authentication depend on each provider.

## Platforms

| | Windows | Android |
| --- | --- | --- |
| Interface | Rust, Tauri, native WebView2 | Native Kotlin, single Activity, Android WebView |
| Layout | Resizable, horizontally navigable columns | Adaptive phone and tablet layouts |
| Profiles | Persistent WebView2 profiles | AndroidX WebKit profiles on supported providers |
| Filtering | Rust adblock engine, limited cosmetic filtering | Rust adblock engine via native integration; network filtering |
| Status | 0.1.3 local release build | Signed Android 0.1.0-rc.2 prepared; in-place device upgrade check pending |

Both applications live in this repository and can be built independently. No public stable release or GitHub release has been issued as of this documentation update.

## Getting started

### Windows

Requires 64-bit Windows 11 and the [Microsoft Edge WebView2 Evergreen Runtime](https://learn.microsoft.com/microsoft-edge/webview2/concepts/distribution).

The local 0.1.3 portable build is produced under `target/windows_0_1_3/`. Launch `release/polydeck-plus.exe` directly, or extract the portable ZIP. Release builds open without a console window.

The package is unsigned. Windows may display a publisher/security warning; follow applicable security policies. An NSIS installer has not yet passed clean-host installation and upgrade validation.

See the [Windows installation and data guide](docs/WINDOWS_INSTALLATION_AND_DATA.md), [0.1.1 console hotfix report](docs/evidence/f7/WINDOWS_0.1.1_CONSOLE_HOTFIX.md), [0.1.2 content dark mode report](docs/evidence/win_0_1_2/WINDOWS_0.1.2_CONTENT_DARK_MODE.md), and [Phase H release baseline](docs/evidence/phase_h/PHASE_H_RELEASE_BASELINE.md).

### Android

The native Android project lives in `android/`. A signed `0.1.0-rc.1` ARM64-capable APK is prepared for sideloading and OnePlus 15 / OnePlus Pad 3 testing. Emulator evidence covers profile isolation, adaptive layouts, filtering, Feed Rewind and content darkening; fresh G6 regression and physical-device acceptance remain pending.

The release package, checksum, installation notes and owner checklist are under `target/android_0_1_0_rc1/`. The signing identity is stored locally outside the repository for future compatible updates. No Google Play Store distribution is required or currently planned.

## Development

### Windows

Install the stable Rust MSVC toolchain, Visual Studio C++ build tools, Windows SDK and Node.js for frontend tests.

From the repository root:

```powershell
cargo fmt --all -- --check
cargo test --locked --offline
node --test tests/web/*.test.cjs
```

See the [Windows build report](docs/evidence/f7/WINDOWS_0.1.1_CONSOLE_HOTFIX.md) for release packaging.

### Android

Install Android Studio, the Android SDK/NDK, a compatible JDK and Rust Android targets. Use the project's Gradle Wrapper and follow the [Android development setup](docs/ANDROID_DEVELOPMENT_SETUP.md).

From the repository root in a configured PowerShell session:

```powershell
. .\scripts\android\enter-android-dev.ps1
Push-Location .\android
.\gradlew.bat :app:assembleDebug
Pop-Location
adb install -r .\android\app\build\outputs\apk\debug\app-debug.apk
adb shell am start -n com.polydeck.plus/.MainActivity
```

The setup guide also documents the phone and tablet emulator scripts.

## Local data and privacy

Workspaces, preferences and browser profiles are stored locally. Websites manage their own authentication.

On Windows, normal application data lives under `%LOCALAPPDATA%\PolydeckPlus`:

- `config\workspaces.json` — workspace configuration.
- `config\browser-profiles.json` — profile names and assignments.
- `phase-c\webview-data\` — sensitive WebView2 profile and session data.
- `config\filter-lists\` — filter-list data and update state.

Android uses app-private storage. Treat browser profile data as sensitive; do not upload it or include it in bug reports. No supported cross-device profile migration or synchronization is provided. Keep application binaries separate from user data. For Windows layout-only backups and updates, follow the [data guide](docs/WINDOWS_INSTALLATION_AND_DATA.md).

Filter lists are obtained from official EasyList sources over HTTPS; publisher signatures are not independently verified.

## Known limitations

- Website compatibility is not guaranteed; some authentication flows and narrow layouts may behave differently from a conventional browser.
- Android profile isolation and automatic content darkening depend on the installed WebView provider. Eight configured columns are supported, but sustained eight-WebView operation has not yet been validated on Android.
- Android network interception has limited request context and redirect/scheme coverage. Cosmetic filtering is currently disabled on Android.
- Blocking and automatic darkening can affect website appearance or behavior.
- Feed Rewind and automatic navigation visibility may not work with nested website scroll containers.
- Safe browser-profile deletion, semantic reading-position restoration, RSS/Atom, extensions and cloud synchronization are deferred.
- Windows formal release acceptance, installer validation and some performance/lifecycle checks remain outstanding. Android physical-device acceptance is pending; intermittent tablet redraw behavior has been documented.

## Documentation

- [Development roadmap](docs/ROADMAP.md)
- [Product backlog](docs/PRODUCT_BACKLOG.md)
- [Windows acceptance record](docs/evidence/f7/F7_5_WINDOWS_FINAL_ACCEPTANCE.md)
- [Android architecture and feasibility](docs/G1_ANDROID_ARCHITECTURE_FEASIBILITY.md)
- [Android development setup](docs/ANDROID_DEVELOPMENT_SETUP.md)
- [Android adaptive UI](docs/evidence/g3/G3_ANDROID_ADAPTIVE_UI.md)
- [Android workspaces and profiles](docs/evidence/g4/G4_ANDROID_WORKSPACES_PROFILES.md)
- [Android filtering and Feed Rewind](docs/evidence/g5/G5_ANDROID_ADBLOCK_FEED_REWIND.md)
- [Android content dark mode](docs/evidence/g5_4/G5_4_ANDROID_CONTENT_DARK_MODE.md)
- [Android release candidate and G6 verification](docs/evidence/g6/G6_ANDROID_RELEASE_CANDIDATE.md)
- [Android device test checklist](docs/evidence/g6/PRODUCT_OWNER_DEVICE_TEST_CHECKLIST.md)

## Project and license

Polydeck+ is a personal, non-commercial open-source project. Others are welcome to use or fork it under its license, without a guarantee of support or compatibility. It is not affiliated with any website provider.

Licensed under the [Apache License 2.0](LICENSE). See [third-party notices](THIRD_PARTY_NOTICES.md) for dependency and filter-list licensing.
