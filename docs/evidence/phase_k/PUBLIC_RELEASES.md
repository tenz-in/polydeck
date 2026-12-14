# Phase K — Public GitHub Releases

## Product Owner acceptance

The Product Owner accepted Android 0.1.4 (version code 8) for public release on 2026-12-11. This is separate from the final functional acceptance of Windows 0.1.4 and Android 0.1.0 recorded on 2026-12-10. Historical technical records remain unchanged: J4's requested agent-side physical gesture checks were pending, and are not presented as agent-verified passes.

## Published releases

| Platform | Version/tag | Release page | Source commit |
| --- | --- | --- | --- |
| Windows | 0.1.6 / `windows-v0.1.6` | [Windows 0.1.6](https://github.com/tenz-in/polydeck/releases/tag/windows-v0.1.6) | `77f56fa` |
| Android | 0.1.4, code 8 / `android-v0.1.4` | [Android 0.1.4](https://github.com/tenz-in/polydeck/releases/tag/android-v0.1.4) | `04d10c7` |

The Windows release is explicitly a portable application, not an installer. It is unsigned. The Android release is a signed ARM64 APK, package ID `com.polydeck.plus`, using the established signing identity. The releases have independent tags and pages; Windows 0.1.6 remains the repository's GitHub “Latest” release. The README contains separate platform links and an all-releases link.

## Artifacts and verification

| Artifact | Local build output | SHA-256 |
| --- | --- | --- |
| Windows executable | `target/windows_0_1_6/release/polydeck-plus.exe` | `e63b0c033f8cd29adda7c36ddfaee65d08e16527e8c75b6d17721b473f3bdae9` |
| Windows portable ZIP | `target/windows_0_1_6/PolydeckPlus-0.1.6-win-x64.zip` | `ce7746f94924627c93c2a00098a15855867e50516598d367079759785d4e49ac` |
| Android signed APK | `target/android_0_1_4/PolydeckPlus-0.1.4-android-arm64.apk` | `7e8d4d2bb6a416120616830170b77676d5129b5e84479b20e319768633f37297` |

Per-platform `SHA256SUMS.txt` files are attached to the releases. Local hashes matched both manifests before upload. GitHub's displayed asset digests matched the Windows executable and ZIP hashes.

- Windows was rebuilt with `cargo build --release --locked --offline`. The PE subsystem is `2` (GUI/no console); Authenticode reports `NotSigned`, as documented. The ZIP contains `LICENSE`, `THIRD_PARTY_NOTICES.md`, MPL-2.0, filter-list notices, installation instructions and release notes.
- Android APK signature verification and ZIP alignment passed. Package metadata reports `com.polydeck.plus`, version `0.1.4`, code `8`, minimum SDK 24 and target SDK 36. The signer certificate SHA-256 is `22626514f9a647455277ce33721c2babb6397d82ee8b1b83fcc3ea22d7241dd2`, continuous with the established release identity.
- Both public release pages and their listed assets were visible in the GitHub interface. Read-only HTTP HEAD checks to all five public asset URLs returned `200` with the expected content types. GitHub's published asset metadata reports the same SHA-256 digests as the local Windows and Android manifests. The README points to each versioned release page, not the generic latest-release page for both platforms.

## Requirements, updates and known limitations

- Windows: Windows 11 x64 and Microsoft Edge WebView2 Evergreen Runtime. Extract the ZIP and run the executable; there is no installer or automatic updater. Close the app before replacing files and keep `%LOCALAPPDATA%\PolydeckPlus` to preserve local data. Windows modifier-wheel navigation remains deferred; ordinary wheel scrolling and horizontal workspace navigation are retained.
- Android: Android 7.0/API 24 or later with a compatible Android System WebView. Sideload the APK; update over the existing installation using the same package ID and signer. Do not uninstall if app data should be kept. WebView capabilities vary by provider, Android request interception has reduced context, cosmetic filtering is disabled, and scroll-responsive behavior may not observe nested website containers.
- The Product Owner accepted Android 0.1.4 for release. J4 agent-side physical gesture verification remains pending as historical technical evidence; this release report does not claim that verification passed.

Signing keys, passwords, local configuration and browser profiles were not included in the repository or release assets.

## J9 maintenance releases

| Platform | Version/tag | Release page | Source commit |
| --- | --- | --- | --- |
| Windows | 0.1.7 / `windows-v0.1.7` | [Windows 0.1.7](https://github.com/tenz-in/polydeck/releases/tag/windows-v0.1.7) | `2ccb7d2` |
| Android | 0.1.6, code 10 / `android-v0.1.6` | [Android 0.1.6](https://github.com/tenz-in/polydeck/releases/tag/android-v0.1.6) | `2ccb7d2` |

The Windows release provides `polydeck-plus.exe`, `PolydeckPlus-0.1.7-win-x64.zip` and `SHA256SUMS.txt`. The Android release provides the signed `PolydeckPlus-0.1.6-android-arm64.apk` and `SHA256SUMS.txt`. The portable Windows ZIP contains the license and third-party notices. The README and installation guides link directly to each platform's release page.

Local SHA-256 values:

| Asset | SHA-256 |
| --- | --- |
| Windows executable | `27f049aa6aca199d1fa76adc55630287505c18c849a6c909e852a452a7489c3b` |
| Windows portable ZIP | `d0468500131910ec246b2d151a0f98323abaccff0ecb6d37708fc92dfa4e7b16` |
| Android APK | `76f1f3ee68e8f50c299b9651ec384c3dbea457d0099b1b68104e9ab4e2c671d9` |

All five release asset URLs (the three Windows files and two Android files) returned HTTP 200 to read-only HEAD checks. The GitHub release pages are public. The Android package ID, version code and certificate continuity were verified by the release build script. Windows window-geometry logic passed focused tests; interactive resize/move/maximize/restart behavior and live Reddit overlay behavior remain unverified in practical use. Android live Reddit overlay and phone viewport behavior also need physical-device confirmation. See the [J9 maintenance release report](../j9/J9_PUBLIC_MAINTENANCE_RELEASES.md) and platform release notes for details.
