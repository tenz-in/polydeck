# J6 Android Phone Viewport Stability

## Finding and correction

The active column and the horizontal viewport are separate state. Before J6, each phone WebView lived inside the same native `HorizontalScrollView` used by the tablet. Focus changes inside a WebView could invoke Android's child focus/rectangle visibility path, which is allowed to scroll that parent even when `activeColumnId` remains unchanged. The existing phone touch listener only declined parent interception below the tablet column-header strip; that strip is hidden on phones, leaving the top of a phone page vulnerable to parent gesture interception as well. This is a native viewport path and does not require a profile defect or Bluesky-specific behavior.

Phone layouts now use explicit paging: the parent does not intercept phone touch streams, and native child-focus / rectangle-visibility requests cannot scroll the horizontal viewport. Only `scrollToColumn` paging requests may move the viewport in phone mode. The existing WebView direction-locked swipe handler still decides intentional horizontal column navigation; vertical website gestures remain with the WebView. Tablet parent scrolling and multi-column layout are unchanged. Viewport movement is checked against the stable active column ID and corrected if it drifts unexpectedly.

## Diagnostic fallback

Runtime reproduction on the reported physical Bluesky scenario was not available in this execution. The app menu on phone builds now provides **Start viewport diagnostics** and **Copy viewport diagnostic report**. Start recording, reproduce the scroll, open the column menu, and copy the report; paste the clipboard text into the owner’s report. Events include monotonic timestamps, stable app column IDs, selection reason, gesture direction/deltas, toolbar visibility, native focus/rectangle requests, selected-page target, and viewport X. The bounded in-memory log excludes URLs, webpage content, credentials, and authentication state; it is not persisted and requires no ADB.

## Evidence and limits

- Automated/source verification: phone paging mode blocks native focus-driven scroll requests and parent touch interception; explicit previous/next, picker, and accepted WebView horizontal-swipe paths still call the page navigation method. Tablet behavior remains on the existing native scrolling path.
- Build/package verification: run `scripts/android/build-android-j6.ps1`; it builds signed Android 0.1.5 (code 9), checks the established certificate, package ID, ABI libraries, alignment, and SHA-256.
- Agent runtime verification of the reported Bluesky regression: pending. The existing phone AVD did not reach device enumeration and the ADB daemon failed during startup; no app runtime test was possible. No runtime resolution claim is made. Product Owner confirmation on the physical phone remains pending.
- Other websites' internal focus behavior and tablet gesture behavior were not re-tested on physical devices.

## Release

- Version: Android 0.1.5, version code 9.
- Application ID: `com.polydeck.plus`; existing signing identity retained.
- APK: `target/android_0_1_5/PolydeckPlus-0.1.5-android-arm64.apk`. SHA-256: `f7dffe4750f59516b01d00a276fe2cbcc3e95fd930a3c4b972804b725a766c13`.
