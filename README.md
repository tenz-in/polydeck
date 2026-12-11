# Polydeck+

**Your web. In parallel.**

Polydeck+ is an open-source, local-first workspace browser for Windows and Android. Organize websites into independent, resizable columns and workspaces while the original websites remain the main content.

## Final accepted release

The Product Owner granted final functional acceptance on **December 10, 2026**.

| Platform | Stable version | Package |
| --- | --- | --- |
| Windows | 0.1.4 | 64-bit executable and portable ZIP |
| Android | 0.1.0 (version code 4) | Signed sideload APK, application ID `com.polydeck.plus` |

The release is local and ready for Product Owner distribution. GitHub release publication remains subject to separate explicit approval. Current release checksums and acceptance evidence are recorded in [Phase I final release](docs/evidence/phase_i/FINAL_RELEASE.md); prepared release descriptions are in [GitHub release notes](docs/evidence/phase_i/GITHUB_RELEASE_NOTES.md).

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

- **Windows:** extract the portable ZIP supplied by the Product Owner and verify it against the accompanying checksum. Close Polydeck+ before replacing the package. Keep `%LOCALAPPDATA%\PolydeckPlus` intact to retain workspaces and WebView2 sessions. See the [Windows installation and data guide](docs/WINDOWS_INSTALLATION_AND_DATA.md).
- **Android:** install the signed APK through Android's package installer. For updates, choose **Update** over the existing `com.polydeck.plus` app; do not uninstall first. Stable 0.1.0 is version code 4 and keeps the established RC signing identity so app-private workspaces, settings, browser profiles and sessions remain in place. See [Android installation and update instructions](docs/ANDROID_INSTALLATION_AND_UPDATE.md).

Release files and checksums are prepared in ignored local `target/` directories. The repository contains no signing keys, credentials, local settings or browser profiles. GitHub release publication has not been performed.

## Known limitations

- Website behavior, authentication and layout depend on each site's WebView compatibility.
- Android profile capabilities depend on the installed WebView provider. Android request interception has less context than a full browser; cosmetic filtering is disabled there.
- Feed Rewind and phone scroll-responsive navigation may not recognize nested website scroll containers.
- Windows requires the Microsoft Edge WebView2 Evergreen Runtime and its release package is unsigned. The portable build is the supported package; installer validation is not part of this accepted release.
- The project has no automatic updater, account, synchronization or supported browser-profile export/migration.

Historical technical criteria that were not run or passed in the development environment remain identified in the phase acceptance ledgers. They are not presented as agent-verified passes and did not prevent the Product Owner's final functional acceptance of the personal-use release. See [the acceptance record](docs/evidence/phase_i/FINAL_RELEASE.md).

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

Feature development is complete. Future work is limited to maintenance, compatibility updates, security fixes and enhancements explicitly requested by the Product Owner. Possible future features such as RSS/Atom, browser extensions, semantic reading-position restoration and synchronization are optional enhancements, not incomplete requirements of this release.

Polydeck+ is a personal-use open-source project and makes no third-party compatibility or support guarantees. It is not affiliated with website providers. Licensed under the [Apache License 2.0](LICENSE); see [third-party notices](THIRD_PARTY_NOTICES.md).
