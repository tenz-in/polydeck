# Android 0.1.0-rc.1 Installation

1. Copy `PolydeckPlus-0.1.0-rc.1-android-arm64.apk` to the OnePlus device using USB or another owner-controlled file transfer.
2. Open the APK in Files and follow Android's package installer prompts. If Android asks, allow that file source to install apps.
3. Open **Polydeck+**. No account or Play Store access is required.
4. For later RC updates, open the newly signed APK and choose **Update**. The release script uses the same local signing identity so Android can preserve app configuration and WebView profile data.

If a debug-signed Polydeck+ build is already installed, Android will reject this RC as an update because the signatures differ. Uninstalling the debug build removes its local workspaces and browser profiles. Do not remove an existing copy with data you want to keep; install the RC on a clean test device or decide on a separate data-preservation plan first.

The signing keystore and DPAPI-protected password store are local to the Windows build account and are not part of the APK package or repository. Preserve them securely to build compatible updates.
