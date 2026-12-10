# Android Installation and Updates

Polydeck+ for Android is distributed as a sideloadable APK. Google Play or a Google account is not required.

## Install

1. Transfer `PolydeckPlus-0.1.0-android-arm64.apk` to the Android device using an owner-controlled method.
2. Open the APK with the Android package installer and follow its prompts. If needed, allow the chosen file manager to install apps.
3. Open Polydeck+. The application ID is `com.polydeck.plus`.

## Update

Open a newer signed Polydeck+ APK and select **Update**. Do not uninstall first: Android uninstall removes the application's workspaces, settings and browser profile data. Stable 0.1.0 is version code 4, uses the established RC release signer, and is designed to update the accepted RC.3 installation in place. The package must retain the same application ID and signing identity, and have a higher version code.

The release signing keystore and its protected password file are machine-local under `%USERPROFILE%\.android\polydeck-plus-signing\`. Keep them private and backed up securely; they are not included in this repository or APK. Without the original signing key, Android will reject future APKs as updates.

## Data and limits

App data lives in Android's private application storage. Android WebView profiles contain sensitive login/session data and are not a supported export format. No cloud sync or cross-device profile migration is provided. A WebView provider update can change supported multi-profile or darkening capabilities.
