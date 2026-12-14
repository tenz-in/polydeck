# Polydeck+

**Your web. In parallel.**

Polydeck+ is an open-source, local-first workspace browser for Windows and Android. Organize websites into independent, resizable columns and workspaces while the original websites remain the main content.

## Current releases

Polydeck+ is available for Windows and Android. The current public downloads are listed below.

| Platform | Stable version | Package |
| --- | --- | --- |
| Windows | 0.1.7 | 64-bit executable and portable ZIP |
| Android | 0.1.6 (version code 10) | Signed sideload APK, application ID `com.polydeck.plus` |

## Download

| Platform | Release |
| --- | --- |
| **Windows** | [Download for Windows](https://github.com/tenz-in/polydeck/releases/tag/windows-v0.1.7) — portable, unsigned x64 executable or ZIP; not an installer. Requires Windows 11 and Microsoft Edge WebView2 Evergreen Runtime. |
| **Android** | [Download for Android](https://github.com/tenz-in/polydeck/releases/tag/android-v0.1.6) — signed ARM64 APK for sideloading. Requires Android 7.0 (API 24) or later and a compatible Android System WebView. Update over the existing app to retain data. |
| All versions | [All GitHub Releases](https://github.com/tenz-in/polydeck/releases) |

Windows updates are installed by closing Polydeck+ and replacing the portable files; keep `%LOCALAPPDATA%\PolydeckPlus` intact. Android updates are installed by opening the newer APK and choosing **Update**; do not uninstall first. Windows binaries are unsigned, and Android installation may require allowing the chosen file manager to install apps. See the platform installation guides below.

## Features

- Persistent workspaces with independent columns, custom URLs, ordering and widths.
- Persistent, isolated browser profiles shared by columns assigned to the same profile.
- Adaptive Android phone and tablet layouts; multi-column Windows layout.
- Light, Dark and System appearance, with native website color schemes and optional Chromium darkening.
- Optional ad and tracker blocking with EasyList/EasyPrivacy updates.
- User-initiated, bounded Feed Rewind.
- Website navigation in native WebView2 on Windows and Android WebView on Android.

## Screenshots

| Windows Light | Windows Dark |
| --- | --- |
| ![Windows Light](docs/assets/screenshots/windows-light.png) | ![Windows Dark](docs/assets/screenshots/windows-dark.png) |

| Android phone Light | Android phone Dark | Android tablet multi-column |
| --- | --- | --- |
| ![Android phone Light](docs/assets/screenshots/android-phone-light.webp) | ![Android phone Dark](docs/assets/screenshots/android-phone-dark.webp) | ![Android tablet multi-column](docs/assets/screenshots/android-tablet-multi-column.jpg) |

## Install and update

- **Windows:** download the [Windows 0.1.7 release](https://github.com/tenz-in/polydeck/releases/tag/windows-v0.1.7), extract the portable ZIP, and verify it against `SHA256SUMS.txt`. Close Polydeck+ before replacing the package. Keep `%LOCALAPPDATA%\PolydeckPlus` intact to retain workspaces and WebView2 sessions. See the [Windows installation and data guide](docs/WINDOWS_INSTALLATION_AND_DATA.md).
- **Android:** download the [Android 0.1.6 release](https://github.com/tenz-in/polydeck/releases/tag/android-v0.1.6) and install the signed APK through Android's package installer. For updates, choose **Update** over the existing `com.polydeck.plus` app; do not uninstall first. Version code 10 retains the established release signing identity so app-private workspaces, settings, browser profiles and sessions remain in place. See [Android installation and update instructions](docs/ANDROID_INSTALLATION_AND_UPDATE.md).

Release files and checksums are published on the platform release pages above. The repository contains no signing keys, credentials, local settings or browser profiles.

## Known limitations

- Website behavior, authentication and layout depend on each site's WebView compatibility.
- Android profile capabilities depend on the installed WebView provider. Android request interception has less context than a full browser; cosmetic filtering is disabled there.
- Feed Rewind and phone scroll-responsive navigation may not recognize nested website scroll containers.
- Windows requires the Microsoft Edge WebView2 Evergreen Runtime and its release package is unsigned. The portable build is the supported package; installer validation is not part of this accepted release.
- Windows window-state recovery is covered by automated geometry tests; interactive monitor-change and close/restart behavior has not yet been confirmed in everyday use.
- Reddit's app-promotion filtering is included on both platforms; live overlay suppression and physical-device behavior have not yet been fully verified.
- The project has no automatic updater, account, synchronization or supported browser-profile export/migration.

The initial release was functionally tested on physical devices. Some additional maintenance checks remain unverified; see the [release and verification record](docs/evidence/phase_i/FINAL_RELEASE.md) and [current maintenance release report](docs/evidence/j9/J9_PUBLIC_MAINTENANCE_RELEASES.md) for details.

## Development

Windows uses Rust, Tauri and WebView2. Android uses a standalone native Kotlin Activity and Android WebViews, with the shared filtering component built in Rust.

Run Rust and frontend checks from the repository root:

```powershell
cargo fmt --all -- --check
cargo test --locked --offline
node --test tests/web/*.test.cjs
```

Android development uses the Gradle Wrapper, Android SDK/NDK, JDK 17 and Rust Android targets. See [Android development setup](docs/ANDROID_DEVELOPMENT_SETUP.md).

## Project status and license

Feature development is complete. Future work focuses on maintenance, compatibility updates, security fixes and selected enhancements. Possible future features such as RSS/Atom, browser extensions, semantic reading-position restoration and synchronization are optional enhancements, not incomplete requirements of this release.

Polydeck+ is a personal-use open-source project and makes no third-party compatibility or support guarantees. It is not affiliated with website providers. Licensed under the [Apache License 2.0](LICENSE); see [third-party notices](THIRD_PARTY_NOTICES.md).
