# Polydeck+ Android 0.1.5

Maintenance hotfix, version code 9.

- Stabilizes phone paging against native WebView focus and child-visibility scroll requests.
- Preserves explicit previous/next, picker and horizontal swipe navigation.
- Adds opt-in, bounded, URL-free viewport diagnostics accessible from the phone column menu and copyable without ADB.

Install by opening `PolydeckPlus-0.1.5-android-arm64.apk` and choosing **Update**. Do not uninstall first; uninstalling removes workspaces, settings, browser profiles and website sessions. The package ID (`com.polydeck.plus`) and established release signing identity are retained.

The APK is built and signed, but the reported Bluesky scrolling behavior was not reproduced in this environment. Physical-device owner verification is pending; see [J6 evidence](J6_ANDROID_PHONE_VIEWPORT_STABILITY.md).
