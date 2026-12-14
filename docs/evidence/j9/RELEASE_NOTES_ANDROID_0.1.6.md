# Polydeck+ for Android 0.1.6

Maintenance release, version code 10.

- Includes the shared Reddit app-promotion cosmetic filtering update when Block Ads is enabled.
- Retains the existing phone viewport stability behavior, workspaces, columns, browser profiles, themes, navigation and bounded Feed Rewind.
- Uses the same application ID and established release signing identity as prior versions.

Install `PolydeckPlus-0.1.6-android-arm64.apk` through Android's package installer and choose **Update** when prompted. Do not uninstall first: uninstalling removes workspaces, settings, browser profiles and website sessions.

## Requirements and limits

- Android 7.0/API 24 or later and a compatible Android System WebView.
- Sideloading is required; Google Play is not used.
- The Reddit overlay rule is included, but live overlay suppression, normal scrolling and ordinary dialog behavior have not yet been confirmed on a physical device. Phone viewport stability also needs practical device confirmation.
- Android WebView cosmetic filtering depends on the page's styling context and provider behavior. Closed shadow roots and future Reddit markup changes may limit matching.
