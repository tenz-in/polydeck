# Polydeck+ for Android 0.1.4

Android maintenance release, version code 8. Package ID: `com.polydeck.plus`.

## Included

- Stabilized selected-column identity through layout changes and persistence callbacks.
- Added workspace and application settings to the tablet's existing column menu.
- Preserves the accepted compact phone and tablet navigation design.

## Requirements and installation

- Android 7.0 (API 24) or later and a compatible Android System WebView provider.
- Install `PolydeckPlus-0.1.4-android-arm64.apk` through Android's package installer. Sideloading is used; Google Play and a Google account are not required. If prompted, allow the chosen file manager to install apps.
- To update, open the APK while Polydeck+ is installed and choose **Update**. Do not uninstall first; uninstalling removes workspaces, settings, browser profiles and website sessions.
- The APK uses the established release signing identity. Verify it using `SHA256SUMS.txt`.

## Known limitations

- WebView profile and content-darkening capabilities depend on the installed Android System WebView provider.
- Android request interception has less request context than a full browser; cosmetic filtering is disabled.
- Feed Rewind and phone scroll-responsive navigation may not observe nested website scroll containers.
- The J4 report records agent-side physical gesture verification as pending; functional Product Owner acceptance is recorded separately.
