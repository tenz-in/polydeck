# Android Development Setup

**Status:** Operational on this Windows laptop. Verified 2026-12-09.

## Installed environment

Windows 11 Home 25H2 (build 26200.10248), x64; Intel Core i5-10500H and 16 GB RAM. The owner confirmed virtualization is enabled in Task Manager. Windows reports a hypervisor present and virtualization-based security running. Android Emulator's `-accel-check` reports **WHPX is installed and usable**. The earlier contradictory processor WMI flags were not a valid basis for a BIOS diagnosis. No BIOS change, Windows feature change, administrator action or restart was needed for the working setup.

The initial host inventory reported approximately 270 GB free on C: and 786 GB free on D:. Existing stable Rust 1.99.1 was reused; Android Studio, SDK/NDK, JDK and global Gradle were initially absent.

| Component | Version | Path / notes |
|---|---|---|
| Android Studio | 2026.2.3.6 (AI-262.10968.63.2623.17128235) | `%LOCALAPPDATA%\Programs\android-studio`; official Google ZIP, per-user install |
| Bundled JDK (JBR) | OpenJDK 25.0.4.1 | `%LOCALAPPDATA%\Programs\android-studio\jbr` |
| Android SDK | Command-line tools 24.0 | `%LOCALAPPDATA%\Android\Sdk\cmdline-tools\latest` |
| SDK platforms | Android API 36 emulator image; API 37 platform added by the Tauri/Gradle build | `%LOCALAPPDATA%\Android\Sdk\platforms` |
| Platform Tools / ADB | 37.0.3 | `%LOCALAPPDATA%\Android\Sdk\platform-tools` |
| Android Emulator | 37.3.10 | `%LOCALAPPDATA%\Android\Sdk\emulator`; WHPX acceleration |
| Build Tools | 36.1.0; Gradle also installed 36.0.0 | `%LOCALAPPDATA%\Android\Sdk\build-tools` |
| NDK | 29.0.14206865 | `%LOCALAPPDATA%\Android\Sdk\ndk\29.0.14206865` |
| Rust | rustc/cargo 1.99.1 stable | Existing toolchain reused; targets `aarch64-linux-android`, `armv7-linux-androideabi`, `i686-linux-android`, `x86_64-linux-android` installed |
| Tauri CLI | 2.13.0 | Installed to the existing per-user Cargo bin directory |
| Gradle | No global install | Project Gradle Wrapper used; the isolated smoke build used Gradle 9.9.2 |

The Android command-line SDK accepted the installed package licenses under the owner's authorization. No Google account, Play Store image or physical device is required. User-scoped `ANDROID_HOME`, `ANDROID_SDK_ROOT`, `JAVA_HOME`, `NDK_HOME` and PATH entries are configured. Dot-source `scripts/android/enter-android-dev.ps1` to load these values into an already-open PowerShell session; new sessions receive the persistent user settings. Browser profiles were not accessed or changed.

## Emulators

Both AVDs share `system-images;android-36;google_apis;x86_64` (no Play Store), with 3 GB RAM, 4 virtual CPUs, GPU auto, multitouch and sensor orientation enabled. They are configured to boot portrait and support landscape rotation.

The shared image is under `%LOCALAPPDATA%\Android\Sdk\system-images\android-36\google_apis\x86_64`; AVD definitions and data are under `%USERPROFILE%\.android\avd`.

| AVD | Display profile | Device profile |
|---|---|---|
| `Polydeck_Phone` | 1272×2772, 450 dpi (approx. 6.78 in) | Pixel 10 Pro XL profile with OnePlus 15 display/manufacturer approximation |
| `Polydeck_Tablet` | 3392×2400, 315 dpi (approx. 13.2 in, 7:5) | Pixel Tablet profile approximating OnePlus Pad 3 |

The tablet's first boot took longer while Android scanned the shared image; subsequent boots use its snapshot. For this 16 GB laptop, start the AVDs individually unless simultaneous use is useful and memory is available. The tablet is left running with the native Kotlin app in the foreground for owner inspection.

## Verification record

Evidence below is agent-verified runtime unless otherwise stated.

| Check | Result |
|---|---|
| Hypervisor / hardware acceleration | `emulator -accel-check`: `WHPX ... is installed and usable`; owner-reported Task Manager virtualization enabled |
| Android Studio | Launched `studio64.exe` from the per-user ZIP installation |
| SDK, JDK, NDK, Rust targets | Accessible through PowerShell; NDK used by the Tauri Android build; all four Rust Android targets listed by rustup |
| ADB | `adb devices -l` connected to each AVD; stop workflow exercised |
| Phone AVD | Booted Android 16 / API 36 with WHPX and GPU auto; standalone Kotlin app launched and showed one browser column |
| Tablet AVD | Booted Android 16 / API 36; reports 3392×2400 at 315 dpi; standalone Kotlin app showed three side-by-side columns |
| Minimal Android app | Isolated Tauri 2.13.0 smoke app compiled for `x86_64-linux-android`, Gradle Wrapper assembled a debug APK, and APK installed/launched on both AVDs; standalone Kotlin app built and launched on both AVDs |
| WebView | Both report preferred/current `com.google.android.webview` 133.0.6943.137 |
| Touch input | ADB-injected tap changed the smoke app status to `Touch input works · 1` on each AVD; standalone app controls are visible and usable |
| Native WebView navigation | Tablet WebView loaded `https://example.com`; three native WebViews were visible in one Activity. Phone showed one column. |
| Persistence | Tablet restored its three-column layout and saved URL metadata after force-stop/relaunch. AndroidX profile cookie/storage isolation and persistence were independently verified in the controlled G1 probe. |
| Orientation | Accelerometer/sensor orientation is configured on both AVDs. Rotation-specific layout/lifecycle testing remains pending for G2. |

The disposable Tauri smoke project and its build outputs live under the ignored `.android-local/` directory. The first native Android app implementation is a separate Gradle project under `android/`; it does not change the Windows Tauri application.

## Native Android app (G2 start)

The initial Kotlin app uses one Activity with native WebViews, a horizontal column strip, per-column width controls, URL entry, and app-private persistence for column count, URLs, and widths. It attaches new WebViews to AndroidX's persistent `polydeck-default` profile when `MULTI_PROFILE` is available. It built and launched on both AVDs; the tablet displayed three columns, loaded the reserved `example.com` documentation page, and restored column metadata after process restart. The app currently has one fixed Default profile; profile creation and selection remain the next product step. Width-control interaction and rotation-specific behavior remain unverified.

Build, install, and launch from PowerShell after loading the Android tools above:

```powershell
Push-Location .\android
.\gradlew.bat :app:assembleDebug
Pop-Location
adb install -r .\android\app\build\outputs\apk\debug\app-debug.apk
adb shell am start -n com.polydeck.plus/.MainActivity
```

`android/app/build/` and local SDK configuration are ignored. The tablet AVD ran the standalone app with three visible columns and restored the three-column metadata after a force-stop/relaunch. The app has not yet been runtime-tested on the phone AVD or against live website navigation.

## Daily PowerShell workflow

Run from the repository root:

```powershell
# Make Android SDK/JDK tools available in this existing shell
. .\scripts\android\enter-android-dev.ps1

# Start a visible AVD window for visual inspection
.\scripts\android\android.ps1 -Action Phone
.\scripts\android\android.ps1 -Action Tablet

# Check devices / stop connected emulator instances
.\scripts\android\android.ps1 -Action Devices
.\scripts\android\android.ps1 -Action Stop
```

Build and install Android apps from PowerShell with the project's pinned toolchain and wrapper, for example `cargo tauri android build --debug --apk --target x86_64 --ci`, followed by `adb install -r <apk-path>` and `adb shell monkey -p <application-id> 1`. The emulator windows remain visible for owner inspection. The first wrapper build downloads its pinned Gradle distribution and dependencies from their official hosts.

## Remaining blockers and owner action

None for the local Android development environment. No admin approval or Windows restart is pending. The first-boot tablet package scan is a one-time delay. Android-specific work on Polydeck+'s existing Windows-native browser architecture remains a separate G1 feasibility decision, not an environment blocker; see [G1 Android Architecture & Feasibility](G1_ANDROID_ARCHITECTURE_FEASIBILITY.md).
