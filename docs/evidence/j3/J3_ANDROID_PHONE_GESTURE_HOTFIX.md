# J3 Android Phone Gesture Hotfix

Android 0.1.3 (version code 7) adds touch-direction locking to the existing phone-only horizontal swipe recognizer. It waits for Android touch slop, classifies clear vertical motion as vertical (which permanently disqualifies the gesture from switching columns), and accepts horizontal motion only when it exceeds slop and is at least 1.5 times the vertical displacement. Ambiguous diagonal motion remains unclassified and cannot switch columns. Multi-touch and cancellation reset the gesture. Website touch events remain unconsumed; tablet behavior is unchanged.

The signed APK is `target/android_0_1_3/PolydeckPlus-0.1.3-android-arm64.apk`, application ID `com.polydeck.plus`. The established release signing certificate was verified (SHA-256 `22626514f9a647455277ce33721c2babb6397d82ee8b1b83fcc3ea22d7241dd2`). APK alignment and ARM64/x86_64 libraries were verified.

SHA-256: `91b68a935b98a77c1e36c408592919196039b7bc224ff5d2149c9191cc851f70`.

ADB remains unavailable in this execution environment. Slow/fast/diagonal vertical gestures, repeated scrolling, toolbar transitions, deliberate swipes at every column, and tablet non-regression therefore remain pending runtime verification on the Product Owner's devices. Source behavior was reviewed; no gesture simulation is reported as a runtime pass.
