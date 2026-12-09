# G3.2 Android Stability

**Status:** G3 accepted; G4 has started. Runtime checks used the Android 16/API 36 phone and tablet AVDs.

## Changes

- Aligned the application overflow control at the right edge of the workspace bar.
- Added a 1 dp divider between tablet columns while keeping their current widths and compact headers.
- Removed an unnecessary insets request from theme updates. When the effective light/dark palette changes, the app requests a next-frame WebView redraw; it does not recreate a WebView, call `loadUrl`, or clear profile data.

## Verification

- **Agent-verified build:** `:app:assembleDebug` succeeded with the project Gradle wrapper.
- **Agent-verified runtime:** the resulting APK installed and launched on `Polydeck_Phone` and `Polydeck_Tablet`. The phone restored its three saved columns and Wikipedia URL. The tablet restored its three saved `example.com` columns after force-stop/relaunch; page content was present in the 15-second and 35-second captures.
- **Agent-verified runtime:** tablet Light, Dark, and System selection updated the shell; Light and Dark both displayed the saved website pages. Theme changes use the existing WebViews, so sessions and current in-memory page state remain with those views.
- **Agent-verified runtime:** the phone’s compact navigation and saved website remained visible after cold launch. G3.1 scroll-responsive phone behavior and wide tablet navigation remain unchanged.

## Intermittent tablet rendering observation

Some tablet screenshots taken shortly after switching themes showed blank WebView surfaces; in repeat runs the saved pages rendered again without reloading or changing the URLs. The result was intermittent, and the old report’s single Dark screenshot was not representative. A conditional frame redraw is retained as a small refresh hint, but the emulator’s occasional blank capture is not fully reproduced or conclusively explained. The pages restored on cold launch, and no persistent loss of a page was observed. Treat this as an emulator/runtime rendering limitation to watch during G4 rather than a verified app data-loss defect.

The G3.2 build uses the tablet layout and WebView behavior shown in [Light](tablet-landscape-light.png) and [Dark](tablet-landscape-dark.png). The latest phone run is [here](phone-g32-latest.png). The intermediate blank capture and later rendered capture are [8 seconds after redraw](tablet-theme-redraw-8s.png) and [later](tablet-theme-redraw-later.png).

## Remaining limitations

- Scroll observation remains native WebView document scrolling; independently nested website scroll containers are not guaranteed to trigger phone navigation auto-hide.
- Cold-launch page scroll offsets, broad website coverage, and prolonged multi-WebView memory behavior were not part of this bounded pass.
- The transient blank tablet capture did not recur consistently; it should be rechecked on owner hardware if observed during normal use.
