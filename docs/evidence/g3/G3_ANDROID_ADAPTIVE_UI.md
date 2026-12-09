# G3 Android Adaptive UI

**Status:** G3 design accepted by the Product Owner. Runtime evidence below is agent-verified on the existing Android 16/API 36 AVDs; G3.1 and G3.2 refinements are recorded separately.

## Implementation

- Replaced the G2 development controls with a compact native Kotlin shell: workspace selector, application overflow, phone column picker, tablet column strip, and per-column native menus.
- Kept one Activity and the existing native WebViews, AndroidX WebKit profile identities, URL handling, persistent workspaces, and back/reload behavior.
- Phone windows under 600 dp show one full-width active column with previous/next and picker controls. Wider windows show side-by-side columns in a horizontally scrollable strip. Tablet columns keep individual persisted widths; a native width dialog adjusts each column independently.
- Added System, Light, and Dark shell themes with Polydeck+ light/dark accent colors. WebView page colors are not modified.
- Applied system-bar and IME insets and retained views across window-size and orientation changes. Kept the existing debug APK build and dependencies; no UI framework or new dependency was added.

## Runtime verification

- `:app:assembleDebug` completed successfully and the APK installed/launched on both existing API 36 AVDs.
- Controlled `https://example.com` content rendered in phone portrait and landscape and across three tablet columns in portrait and landscape. Phone landscape exposed two columns at once; tablet showed all three at the current widths.
- Opened the application and column menus, changed Light/Dark themes, and exercised an individual tablet column width change from 440 dp to 560 dp. The original three-column tablet workspace was restored after the width test.
- The tablet was left running in landscape; current theme and screenshots are recorded in [G3.2 stability](../g3_1/G3_2_ANDROID_STABILITY.md).

## Review captures

All PNGs are direct emulator screenshots. Phone is 1272×2772 portrait / 2772×1272 landscape; tablet is 2400×3392 portrait / 3392×2400 landscape.

| Review state | Capture |
| --- | --- |
| Smartphone portrait | [phone-portrait.png](phone-portrait.png) |
| Smartphone landscape | [phone-landscape.png](phone-landscape.png) |
| Tablet portrait | [tablet-portrait.png](tablet-portrait.png) |
| Tablet landscape | [tablet-landscape.png](tablet-landscape.png) |
| Tablet Light theme | [tablet-landscape-light.png](tablet-landscape-light.png) |
| Tablet Dark theme | [tablet-landscape-dark.png](tablet-landscape-dark.png) |
| Application menu, Light | [application-menu-light.png](application-menu-light.png) |
| Application menu, Dark | [application-menu-dark.png](application-menu-dark.png) |
| Column menu, Light | [column-menu-light.png](column-menu-light.png) |
| Column menu, Dark | [column-menu-dark.png](column-menu-dark.png) |
| Theme selector | [theme-menu.png](theme-menu.png) |

## Pending review and limitations

- G3.2 reduced the workspace-bar clutter, added a subtle tablet divider, and investigated intermittent blank tablet captures after theme changes. Latest Light/Dark captures render the saved pages; an occasional delayed redraw remains documented in [G3.2 stability](../g3_1/G3_2_ANDROID_STABILITY.md).
- This pass used controlled test content. Bluesky/Reddit compatibility, broad site coverage, keyboard edge cases, accessibility review, and prolonged multi-WebView memory behavior remain unverified.
- WebView engine memory use is higher on the laptop when an emulator is active. Runtime UI remained responsive during these checks; no application crash was observed.
- Release signing and distribution are outside this review iteration.
