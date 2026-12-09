# G3.1 Android Review

**Status:** G3 design accepted. The compact two-row navigation and visual direction were accepted by the Product Owner; G3.1 refinements are recorded here. Runtime evidence is agent-verified on the existing Android 16/API 36 AVDs.

## Implementation

- Reduced application-bar height and visual weight, kept the workspace selector and app menu, and showed only the app mark on phones.
- Replaced the two phone column rows with one compact row for previous/next, the column selector, position, and column menu. Profile information is in the column menu.
- Added native `WebView` scroll observation on narrow layouts. Downward document scrolling animates both app navigation rows away; reverse scrolling reveals them without recreating or reloading the WebView. Menus and dialogs reveal the rows. Wide layouts keep navigation visible.
- Retained the existing multi-column tablet layout and independent column widths. Theme changes affect the application shell and leave website colors untouched.

## Verification

- **Agent-verified runtime:** `:app:assembleDebug` succeeded. The resulting APK was installed and launched on `Polydeck_Phone` and `Polydeck_Tablet`.
- **Agent-verified runtime:** On the phone, a long Wikipedia article was used as public test content. A downward swipe hid both app rows; a reverse swipe revealed them while the same page remained at its scrolled position. The Android system bars remained visible and unchanged.
- **Agent-verified runtime:** The tablet displayed three simultaneous WebViews with individual column headers in landscape. Application and column navigation remained visible while scrolling behavior was disabled for the wide layout.
- **Agent-verified runtime:** Phone Light and Dark themes both rendered with the webpage retaining its own colors. The tablet Light screenshot rendered all three pages.
- No credentials were entered. Reddit was briefly opened logged out during prior scroll checks; final screenshots use public Wikipedia content or the controlled example page.

## Screenshots

- [Phone, navigation visible](phone-portrait-visible.png)
- [Phone, navigation collapsed](phone-portrait-collapsed.png)
- [Phone, reverse scroll reveals navigation](phone-scroll-up-revealed.png)
- [Phone, Dark theme](phone-dark.png)
- [Tablet, landscape Light theme](tablet-landscape-light.png)
- [Tablet, Dark theme](tablet-landscape-dark.png)

## Limits and open issue

- Native `WebView` scroll callbacks observe document scrolling. Scrolling inside a website's independently nested element may not produce a callback, so auto-hide is not guaranteed for such containers. No JavaScript instrumentation was added.
- The G3.2 theme-switch investigation found intermittent blank WebView captures that later rendered page content again. See [G3.2 stability report](G3_2_ANDROID_STABILITY.md); theme changes do not recreate or navigate WebViews.
- Cold launch restores saved columns and URLs. Page position is preserved through theme switches because the existing WebViews remain mounted; cold-launch scroll restoration is not promised.
- The phone emulator is left running with the Android article loaded for Product Owner inspection.

## Review status

G3 visual direction is accepted. Minor stability follow-up and the start of G4 are recorded in the G3.2 report and current roadmap.
