# J9 — Public maintenance releases

## Releases

| Platform | Version/tag | Release page | Assets |
| --- | --- | --- | --- |
| Windows | 0.1.7 / `windows-v0.1.7` | [Windows 0.1.7](https://github.com/tenz-in/polydeck/releases/tag/windows-v0.1.7) | `polydeck-plus.exe`, `PolydeckPlus-0.1.7-win-x64.zip`, `SHA256SUMS.txt` |
| Android | 0.1.6, code 10 / `android-v0.1.6` | [Android 0.1.6](https://github.com/tenz-in/polydeck/releases/tag/android-v0.1.6) | `PolydeckPlus-0.1.6-android-arm64.apk`, `SHA256SUMS.txt` |

The Windows build is an unsigned portable application, not an installer. The Android APK is signed with the established key and retains package ID `com.polydeck.plus`.

## Artifact verification

| Artifact | Local output | SHA-256 |
| --- | --- | --- |
| Windows executable | `target/windows_0_1_7/release/polydeck-plus.exe` | `27f049aa6aca199d1fa76adc55630287505c18c849a6c909e852a452a7489c3b` |
| Windows portable ZIP | `target/windows_0_1_7/PolydeckPlus-0.1.7-win-x64.zip` | `d0468500131910ec246b2d151a0f98323abaccff0ecb6d37708fc92dfa4e7b16` |
| Android signed APK | `target/android_0_1_6/PolydeckPlus-0.1.6-android-arm64.apk` | `76f1f3ee68e8f50c299b9651ec384c3dbea457d0099b1b68104e9ab4e2c671d9` |

- Windows was built with `cargo build --release --locked --offline`. The PE subsystem value is `2` (GUI/no console). The portable ZIP contains the executable, Apache and third-party notices, MPL-2.0 and filter-list notices, installation guidance and release notes. The executable is unsigned.
- Android was built with the Gradle Wrapper. APK signature verification and ZIP alignment passed. Package metadata is `com.polydeck.plus`, version `0.1.6`, code `10`; ARM64 and x86_64 Rust native libraries are included. The signer SHA-256 fingerprint `22626514f9a647455277ce33721c2babb6397d82ee8b1b83fcc3ea22d7241dd2` matches the established signing identity. The signing key and DPAPI-protected secret remained outside Git and the release assets.
- Each local SHA-256 manifest was recalculated against its artifact before upload.

## Installation and verification limits

Windows requires Windows 11 x64 and Microsoft Edge WebView2 Evergreen Runtime. Extract the ZIP and run the executable. Close the app and replace the portable files when updating; retain `%LOCALAPPDATA%\PolydeckPlus`.

Android requires Android 7.0/API 24 or later and a compatible Android System WebView. Install the APK through Android's package installer and choose **Update** over an existing installation. Do not uninstall if app data must be retained. Version code 10 and the matching signer permit an in-place update.

The current builds include the J7 Reddit app-promotion rules and J8 Windows window-state persistence. Automated packaging/signing and geometry tests passed. Live Reddit overlay behavior on physical devices and interactive Windows window resize/move/maximize/restart behavior were not independently confirmed during this release run. Android phone viewport behavior also remains to be checked in practical device use. These runtime checks are limitations, not build or signing failures.

The two release pages are public. Read-only HTTP HEAD checks for all five platform asset URLs returned HTTP 200. Local artifact hashes matched each attached checksum manifest before upload.
