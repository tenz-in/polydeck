# G5 — Android Adblocker & Feed Rewind

**Status:** Implementation and bounded emulator verification complete; ready for Product Owner review before G6.

## Implementation

- Android request matching uses a small JNI bridge to the existing Rust `adblock` engine (`adblock 0.13.6`). Android builds compile it for `x86_64` and `aarch64`; EasyList and EasyPrivacy ship as bundled defaults. No OpenSSL toolchain, VPN, proxy, TLS interception or new UI framework was added.
- Global ad and tracker switches are independent. Columns inherit global settings or override filtering on/off. Exact-origin exceptions and the optional 24-hour foreground auto-update setting persist in app-private preferences. Manual updates fetch the official HTTPS EasyList and EasyPrivacy files, validate their metadata, compile them before activation and atomically save them.
- Feed Rewind uses WebView's native vertical scroll position and bounded animated steps. Soft, Medium, Strong and Extreme cap the operation at 5, 15, 30 and 60 viewport steps, with a 35-second maximum. Dynamically appended root-document content can continue loading; reaching a stable end stops the operation. A per-column native overlay dims the affected WebView at about 65%, shows a reverse-running clock/status and provides Cancel. Lifecycle changes cancel the operation.

## Verification evidence

Evidence below is **agent-verified runtime** on the local Android API 36 emulators. `:app:assembleDebug` succeeded for the fresh APK; the app installed and launched on both AVDs.

- On the phone, a debug-only controlled page requested `ads.test` and `tracker.test`; both failed as expected under the test rules. Independent global switches, column filtering override, origin exception add/remove, manual list update, optional auto-update preference and persistence after force-stop/relaunch were exercised. The downloaded list version persisted. A controlled Feed Rewind completed and advanced through appended content; Extreme displayed its overlay, and tapping Cancel removed it while the fixture still had content to scroll.
- On the tablet, three WebViews rendered side by side. A Soft Rewind overlay dimmed only the selected column while the other two remained visible. The tablet emulator process exited during a later public-site navigation attempt, before a reliable result was captured; this is an **environmental verification interruption**, not a diagnosed app failure.
- No personal credentials were used. Reddit and Bluesky public-site compatibility remain **pending**; the attempt to open Reddit did not produce a reliable capture. Android rendering of public sites and broad real-site blocking effectiveness are not claimed.
- No reproducible application defect was found during this bounded run. Feed Rewind's four intensity endpoints, every cancellation lifecycle edge and long-duration/performance behavior were not exhaustively tested.

Screenshots:

- [Phone controlled blocking fixture](phone-home.png)
- [Phone filter settings and updated lists](phone-filtering.png)
- [Phone Extreme Rewind overlay](phone-rewind-active.png)
- [Phone after Rewind cancellation](phone-rewind-cancel.png)
- [Tablet three-column layout](tablet-landscape.png)
- [Tablet column-scoped Rewind overlay](tablet-rewind.png)

## Android WebView limits

`WebViewClient.shouldInterceptRequest` runs off the UI thread. Its request object exposes URL, headers, method and main-frame status, but not the browser's full initiator/resource context. The implementation infers resource type from available headers and URL and fails open when it cannot classify a request. Android WebView invokes interception only for the initial URL in a redirect chain, and does not invoke it for `javascript:`, `blob:` or local asset URLs. Filtering therefore does not have browser-extension parity, and some redirects or context-dependent rules can be missed. Profile isolation remains supplied by the assigned AndroidX WebView profile/context; the matcher is stateless and does not share cookies or page storage.

Cosmetic filtering is not enabled: this implementation configures the Rust engine for network rules only. There is no simple native WebView hook that safely applies EasyList cosmetic selectors without introducing page script injection and its additional compatibility/security surface. Nested website scroll containers also remain outside native root-WebView scroll observation.

## Build artifact

Fresh debug APK: `android/app/build/outputs/apk/debug/app-debug.apk` (local build output; ignored by Git). The committed Rust crate, Kotlin bridge and Gradle tasks allow a clean build on a configured Android development machine. Current emulator AVD names are `Polydeck_Phone` and `Polydeck_Tablet`.
