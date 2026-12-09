# G2 Android Foundation

**Status:** Implemented and verified on the two API 36 emulator profiles, 2026-12-09. This is a functional development foundation, not the G3 product UI.

## Implementation

- Standalone Kotlin app under `android/`, one Activity, and independent native WebViews. The horizontal strip keeps column views mounted while selecting/navigating; phone Previous/Next focuses a near-full-width column, while the tablet displays multiple live columns at once. Width controls adjust each column; workspace metadata and profile assignments use app-private preferences.
- AndroidX WebKit 1.17.1 `ProfileStore` with a protected `Default` identity and persistent additional named identities. WebViews receive their profile before navigation. Columns assigned to the same identity share a context. `MULTI_PROFILE` is checked at runtime; if unavailable, named-profile creation/selection is disabled and the UI explains the limitation instead of pretending to isolate data. Profile deletion is not implemented.
- Website navigation accepts HTTP(S), reloads, Android Back traverses the active WebView history, and app background/foreground and saved-instance handling pause/resume and restore views. URL/column/profile metadata survives app restarts. No JavaScript bridge was added.

## Verification

Evidence is **agent-verified runtime** unless otherwise stated.

| Check | Result |
|---|---|
| Fresh build | `android/gradlew.bat --no-daemon :app:assembleDebug` succeeded; Gradle 9.9.2, Android Gradle Plugin 9.5.2. APK: `android/app/build/outputs/apk/debug/app-debug.apk`. |
| Phone and tablet | Fresh APK installed and `MainActivity` launched on `Polydeck_Phone` and `Polydeck_Tablet`; tablet was left running in the foreground. WebView provider: `com.google.android.webview` 133.0.6943.137. |
| Multiple views and navigation | Tablet displayed three live website columns in one Activity. Phone column Next/Previous selection was exercised; the selected column loaded `https://example.com/`. Switching away/back retained the WebView instance and page state. |
| Width and orientation | Tablet width increment control was tapped and returned to its original width. Phone was rotated portrait→landscape→portrait; tablet was rotated landscape→portrait→landscape. The Activity remained foregrounded. |
| Background and foreground | Sent the tablet app to Home and relaunched its Activity; the existing task returned to foreground with no crash. |
| Restart and profiles | Tablet retained its three-column workspace, URL fields and `Work` assignment after force-stop/relaunch. Runtime capability was `MULTI_PROFILE=true`. Controlled AndroidX probe confirmed two A-profile WebViews share cookie/localStorage state, a B-profile WebView sees neither, and the assertions still pass after force-stop/relaunch. The probe also retained DOM and scroll position after horizontal switching. |
| Public sites | Unauthenticated Bluesky landing/feed and Reddit public feed loaded on the tablet. No personal credentials were entered. Reddit's optional cookie prompt was dismissed without accepting. |
| Android WebView and build host | SDK/NDK and Android targets remain available as recorded in [setup](../../ANDROID_DEVELOPMENT_SETUP.md); WebView is available on both AVDs. The fresh wrapper build needed approved unsandboxed execution because the default restricted Java subprocess could not write the project directory; no project workaround was added. |

Screenshots: [phone](phone.png) and [tablet](tablet.png). The tablet image shows three side-by-side live columns, including `Work` and `Default` profile assignments.

## Defects encountered and fixed

- Initial profile setup ran before the status view was created and crashed at startup. Initialization order was corrected; subsequent installs and cold launches succeeded.
- New phone columns initially selected before their layout bounds were assigned, so horizontal movement could land on the prior position. Selection now posts the scroll after layout and checks that the requested column is still active.
- The reported Gradle directory-writability failure was isolated to the restricted command execution environment, not Gradle project configuration. Running the standard wrapper with the already authorized elevated execution resolved it.

## Limitations and next step

- **Verified only on this emulator provider:** unsupported-provider behavior is implemented but not exercised against an older WebView provider. Cross-device differences, long-duration/memory behavior and physical hardware remain unverified.
- The current UI is intentionally a basic development surface. G3 should define the phone/tablet experience before product-facing UI work. Also defer profile deletion, popups/downloads/permissions policy, Adblocker, Feed Rewind, and broad site/authentication coverage.
- Next: G3 UX definition, then implement the accepted UI over this Activity/column/profile foundation without replacing the existing Windows app.
