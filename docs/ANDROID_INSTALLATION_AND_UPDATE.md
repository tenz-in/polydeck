# Android Installation and Updates

Polydeck+ for Android 0.1.6 (version code 10) is distributed as a signed sideloadable APK. Google Play or a Google account is not required. Download it from the [Android 0.1.6 GitHub release](https://github.com/tenz-in/polydeck/releases/tag/android-v0.1.6).

## Install

1. Transfer `PolydeckPlus-0.1.6-android-arm64.apk` to the Android device using an owner-controlled method.
2. Open the APK with the Android package installer and follow its prompts. If needed, allow the chosen file manager to install apps.
3. Open Polydeck+. The application ID is `com.polydeck.plus`.

## Update

Open a newer signed Polydeck+ APK and select **Update**. Do not uninstall first: Android uninstall removes the application's workspaces, settings and browser profile data. Version 0.1.6 is code 10 and retains application ID `com.polydeck.plus` and the established release signing identity. Future updates must use that same identity and a higher version code.

The release signing keystore and its protected password file are machine-local under `%USERPROFILE%\.android\polydeck-plus-signing\`. Keep them private and backed up securely; they are not included in this repository or APK. Without the original signing key, Android will reject future APKs as updates.

## Data and limits

App data lives in Android's private application storage. Android WebView profiles contain sensitive login/session data and are not a supported export format. No cloud sync or cross-device profile migration is provided. A WebView provider update can change supported multi-profile or darkening capabilities. Android 7.0 (API 24) or later and a compatible Android System WebView provider are required. See the [Android 0.1.6 release notes](evidence/j9/RELEASE_NOTES_ANDROID_0.1.6.md) for maintenance details and current verification limits.
