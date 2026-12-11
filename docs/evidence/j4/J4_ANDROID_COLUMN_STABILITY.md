# J4 Android Column Stability and Tablet Menu

## Investigation and fix

Selection was stored only as a mutable child index. Reordering/removal and layout restoration could therefore make the selected column depend on transient ordering/viewport calculations. J4 gives every column a stable ID persisted in workspace JSON (legacy records receive an ID on load), preserves active selection by ID through reordering and adaptive layout, and retains the phone-only toolbar-collapse behavior without changing selection.

Debug builds emit privacy-safe `PolydeckGesture` diagnostics for selection transitions (previous/new IDs and reason), gesture classification and deltas, toolbar visibility transitions, and horizontal viewport requests/positions. The diagnostics do not include website URLs or page content. Release builds do not emit them.

The tablet's existing column overflow now includes the workspace picker and management, Add Column, appearance, profile and filtering actions alongside existing column actions. It uses the existing workspace and settings dialogs; no second toolbar was restored.

## Release

- Android 0.1.4, version code 8; package ID `com.polydeck.plus`.
- APK: `target/android_0_1_4/PolydeckPlus-0.1.4-android-arm64.apk`.
- SHA-256: `7e8d4d2bb6a416120616830170b77676d5129b5e84479b20e319768633f37297`.
- Signature matches the established release certificate SHA-256 `22626514f9a647455277ce33721c2babb6397d82ee8b1b83fcc3ea22d7241dd2`; APK alignment and ARM64/x86_64 native libraries verified.

## Verification

The signed release build and package checks succeeded. ADB is still unavailable; requested physical gesture checks across all three columns, toolbar transitions, workspace switching, background/foreground and tablet behavior remain pending owner-device verification. Debug logging is available for a focused follow-up if the regression persists.
