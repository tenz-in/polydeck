# G6 — Android Release Candidate

## Outcome

Prepared a locally signed Android `0.1.0-rc.1` APK for sideloading to the OnePlus 15 and OnePlus Pad 3. This is a release candidate, not physical-device acceptance or a public release.

## Release package

- APK: `target/android_0_1_0_rc1/PolydeckPlus-0.1.0-rc.1-android-arm64.apk`
- Application ID: `com.polydeck.plus`; version name `0.1.0-rc.1`; version code `1`.
- The APK contains ARM64 and x86_64 native filter libraries. x86_64 is included for emulator compatibility.
- `apksigner` verified its v2 signature; `zipalign -c -v 4` passed. Release lint and a clean Rust/Kotlin release build passed.
- Manifest review found only `android.permission.INTERNET`. Cleartext traffic is disabled, backups are disabled, and no debug-only fixture assets are packaged.
- Main and round launcher icons now use the Polydeck+ blue mark.
- Portable install notes, Product Owner checklist, release notes, checksum and representative screenshots are alongside the APK in the release directory. The documentation copies are also in this folder.

Representative screenshots are reused from the G5.4 API 36 review because this execution session could not boot a new x86_64 AVD. They show the unchanged accepted phone portrait and tablet landscape layouts: [phone portrait](../g5_4/phone-native-dark.png) and [tablet landscape](../g5_4/tablet-dark.png). They were copied to `target/android_0_1_0_rc1/screenshots/` for a self-contained local package.

## Signing identity

The stable local identity was created because no existing project release key was present. The RSA 3072-bit PKCS#12 keystore is kept outside the repository at `%USERPROFILE%\.android\polydeck-plus-signing\polydeck-plus-release.p12`, alias `polydeck-plus-android-release`. Its file and directory ACLs are limited to the current user, Windows Administrators and SYSTEM. Generated passwords are stored only in the companion `signing-secrets.dpapi` file, protected by current-user Windows DPAPI. Neither file nor any password is committed or included in release documentation or logs. Use `scripts/android/build-android-release.ps1` for subsequent signed APKs from this Windows user profile. Preserve both local files and back them up securely before moving to another Windows installation; the DPAPI secret cannot be decrypted by another Windows user/profile.

## Verification evidence

Evidence labels follow `AGENTS.md`.

- **Automated:** `:app:clean :app:assembleRelease` succeeded, including `lintVitalRelease`, Kotlin compilation, and clean Rust builds for ARM64 and x86_64.
- **Agent-verified package:** APK signature, alignment, application ID, version, label, permissions, native ABI libraries and release assets were inspected with Android SDK Build-Tools. SHA-256 is recorded in the adjacent `SHA256SUMS.txt`.
- **Automated:** `:app:assembleDebug` also succeeded after the release configuration changes.
- **Prior agent-verified runtime:** the G5.4 report records API 36 phone and tablet checks for theme transitions, algorithmic darkening, public website rendering, and a Feed Rewind smoke check. Those screenshots are reused here as representative UI references; they were captured before this packaging-only version/icon change.
- **Pending at G6:** fresh installation and launch of this signed APK; same-key APK upgrade and data preservation; phone/tablet interaction regression; eight-column stability; and fresh public-site checks.

### Runtime environment limitation

The shell's ADB port 5037 is occupied by a process that does not respond as an ADB server and cannot be identified from this execution context. A separate ADB server starts on port 5038 but cannot see the already-running AVD. Clean local AVD definitions were created under the ignored `.android-local` directory, but this execution context cannot boot x86_64 images: `emulator -accel-check` exits with code 6, and launch reports that x86_64 requires hardware acceleration even though the diagnostic detects Hyper-V/WHPX. No Windows feature, security setting, or existing AVD data was changed. This is an agent execution limitation, not evidence of an application defect. The existing G5.4 owner-device/emulator evidence remains applicable to unchanged app behavior, but does not replace G6 regression verification.

Public compatibility and physical device authentication remain for the Product Owner. No credentials were entered or requested. The Product Owner should use the checklist and report any defects; do not uninstall an existing debug-signed copy containing data to install this differently signed RC.

## Known limitations

- Android WebView filtering still has reduced request context/redirect coverage. CSS-based cosmetic filtering is available under the existing Block Ads setting, but cannot traverse Shadow DOM; J7 adds narrowly scoped Reddit app-promotion host rules.
- Algorithmic darkening depends on the installed WebView provider; nested website scroll containers may not trigger native scroll observation or Feed Rewind.
- Eight configured columns are supported but sustained eight-WebView operation has not been agent-verified.
- The existing intermittent tablet redraw observation remains conditional; G5.4's prior API 36 run rendered successfully after theme changes.
- Physical OnePlus 15 and OnePlus Pad 3 behavior is pending.

See [installation instructions](INSTALLATION.md), [Product Owner device checklist](PRODUCT_OWNER_DEVICE_TEST_CHECKLIST.md), [release notes](RELEASE_NOTES.md), and the [Android G5.4 report](../g5_4/G5_4_ANDROID_CONTENT_DARK_MODE.md).
