# Polydeck+ for Android 0.1.0

First stable Android release, promoted from the accepted 0.1.0-rc.3 build. Version code 4. Package ID: `com.polydeck.plus`.

## Included

- Native Kotlin application with adaptive phone and tablet multi-column layouts.
- Persistent workspaces, columns and isolated AndroidX WebKit browser profiles.
- Native website color schemes and optional algorithmic content darkening.
- Rust ad and tracker filtering and bounded, cancellable Feed Rewind.
- Brand-navy adaptive launcher icon background.

## Requirements and limitations

- Android 7.0 (API 24) or later and a compatible Android System WebView provider.
- Profile isolation and algorithmic darkening depend on WebView provider capabilities. Android request interception has less context than a full browser; cosmetic filtering is disabled.
- Feed Rewind and phone navigation reveal/hide may not observe nested website scroll containers.
- No Google account, Play Store distribution, automatic updater or supported profile export/migration is required or provided.

The Product Owner granted functional acceptance on 2026-12-10. Install the APK as an update over the existing Polydeck+ installation; do not uninstall first if its app data should be retained. Stable 0.1.0 uses the established release signing identity and version code 4.
