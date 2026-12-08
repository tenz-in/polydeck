# F6.2A — Feed Rewind Visual Overlay Feasibility

**Design direction:** owner-approved
**Production implementation:** blocked by the existing F6.2A security/lifecycle gate
**Runtime overlay validation:** PENDING

**F6.2B update — 2026-12-08:** A separate synthetic Windows prototype now has runtime evidence using an owned non-activating top-level layered popup. It was visibly stacked over the selected WebView, accepted Cancel, and left a neighboring WebView independently scrollable. The custom layered-child approach failed to create reliably in the Tauri host and is not the current prototype implementation. Resize/horizontal movement while active, focus assertions, reduced-motion/animation checks, and process-family cleanup remain pending; details are in [F6.2B](F6_2B_CALLBACK_AND_OVERLAY_FEASIBILITY.md).

## Decision

The production overlay should be a Rust-owned, per-column native surface, not shell HTML and not content injected into a website. The smallest candidate for a Windows-only spike is a per-operation Win32 layered child window parented to Polydeck's main HWND and positioned as a sibling above the target native WebView2 child. It would use the geometry already calculated for that column, clipped to the content rectangle below the column header. A native Cancel button would signal the Rust operation controller directly through the window procedure; no Tauri command, page message bridge, or external-WebView capability is needed.

This is a feasibility recommendation, not proof that z-order, hit testing, DPI behavior, animation, or focus behavior works with the actual Wry/WebView2 child HWND arrangement. Do not integrate it into the product until the existing isolated-world scrolling and callback-lifecycle blockers are resolved and this native overlay has passed a synthetic runtime spike.

## Native surface assessment

The shell and website WebViews are native child surfaces. An HTML overlay in the shell cannot be expected to paint above sibling native WebViews; CSS stacking order does not control HWND sibling z-order. The proposed overlay is a separate native child HWND owned by the same top-level Polydeck window, created/shown above the target WebView and moved/resized using the same native geometry snapshot. The `WS_EX_LAYERED` style is documented for child windows starting with Windows 8. Layered windows support per-pixel alpha via `UpdateLayeredWindow`, and sibling child windows can overlap according to z-order. This supports a thin Windows-native experiment on the project's Windows 11 target. It does not establish correct composition over WebView2, nor remove the need to test all layout transitions. [Microsoft: Window Features / Layered Windows](https://learn.microsoft.com/en-us/windows/win32/winmsg/window-features), [Microsoft: UpdateLayeredWindow](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-updatelayeredwindow).

The overlay must be clipped to the target's current visible content bounds, not its unscrolled virtual workspace bounds. Its position and size must be recomputed from the same Rust layout state used for the website WebView whenever the window resizes, DPI changes, columns resize/reorder, horizontal viewport changes, workspace switches, or the target is removed. Show/hide and Z-order calls must stay on the owning UI thread; no WebView creation or blocking wait is needed for this candidate.

### Transparency and blur

For the translucent dim, use a small per-pixel-alpha surface with a black scrim at approximately 45% opacity (alpha about 115/255), keeping icon, status, intensity and button crisp and opaque. The GIF should be rendered at 64 logical pixels, converted to current physical dimensions using the window scale factor. The supplied GIF is 300×300, 91 frames, 623,718 bytes; its frames can be decoded/scaled in native UI code or a small bundled renderer if supported by the chosen Win32 path. No image asset has been copied into the product or spike in this review.

Do not promise the 6–8 px background blur. WebView2's documented controller background color supports fully transparent or opaque only; semi-transparent background colors are rejected. A blur backdrop for a separate child WebView is not a documented way to blur a sibling WebView2 surface. A top-level DWM backdrop would be a different window/composition architecture and would risk affecting more than the target column. A translucent native dim without blur is the preferred fallback. [Microsoft: WebView2 Controller DefaultBackgroundColor](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2controller2), [Tauri 2.13 `WebviewBuilder::background_color`](https://docs.rs/tauri/2.13.0/tauri/webview/struct.WebviewBuilder.html#method.background_color).

## Interaction and lifecycle proposal

- Render only during the active operation; label it **Rewinding…** and show the selected level. Do not display a percentage.
- Place the surface inside only the target column content rectangle, with the icon centered horizontally and 32 logical pixels from the top. The header remains uncovered so its native menu stays reachable.
- Use a standard native button/control for **Cancel Rewind**, routed directly to Rust operation state. Show the overlay until the worker has actually completed/cancelled, then hide it. A cancellation request alone must not hide it.
- Keep the overlay non-activating where supported. Preserve the pre-operation focused WebView and restore it only if focus changed as a side effect of the Cancel click. Do not redirect focus from another column.
- Position the overlay above the targeted WebView but below the owner window's native header/menus; confirm native menu z-order rather than assuming HWND order.
- Animate opacity over 150 ms only when Windows animation preference allows it. Respect reduced-motion preference by showing/hiding without transitions. The GIF should use a static first/representative frame when animation is disabled.
- For a failed overlay creation/update, leave the browser geometry untouched, signal cancellation to Rust, and show a compact existing native notification. Do not fall back to a shell panel or website content.
- Close the overlay synchronously with target removal, workspace switch, operation finish and application shutdown. It owns no WebView2 profile and has no browsing storage.

While active, the overlay intentionally covers input to the affected column's content so the visual dim communicates that Rewind is operating. Other columns have disjoint native bounds and must continue receiving input. The Cancel control is the only required interactive area within the overlay.

## Acceptance ledger

| Criterion | Status | Evidence needed |
|---|---|---|
| Native child layered surfaces are documented on Windows 11 | PASS — platform API capability | Microsoft documents layered child windows on Windows 8+ and per-pixel alpha update. |
| Correct Z-order above actual Wry/WebView2 child views | PENDING | Synthetic running app; verify visible overlap over target only and no overlap on neighbors/header. |
| Target-only clipping and following on resize/reorder/viewport/DPI | PENDING | Exercise all geometry transitions at 100%, 150%, and mixed-monitor movement. |
| Approximately 45% dim; blur fallback | PARTIAL — design | Native alpha is a documented option. Blur is deferred; WebView2 background color does not support semitransparency. |
| 64×64 logical GIF, 150 ms transitions, reduced-motion behavior | PENDING | Verify asset decode/frame timing, scaling and Windows animation preference handling. |
| Cancel button goes directly to trusted Rust controller | PENDING | Native control sends only a fixed cancel action to the one active operation; no page IPC. |
| Focus preservation; header/menu access | PENDING | Verify cancel click, menu open, other-column focus and focus restoration in runtime. |
| Other columns remain functional and independently scrollable | PENDING | Pointer/keyboard/scroll test in at least three native views while one is covered. |
| Overlay removed after completion/cancel/failure/shutdown | PENDING | Repeated and failure-injection lifecycle tests. |
| No new external-content privilege | PASS — proposed design only | Native HWND surface has no WebView and no Tauri command/capability. Runtime implementation audit still required. |

## Gate relationship

This visual refinement does not satisfy or waive the original F6.2A prerequisites. Production remains blocked by: (1) no actual WebView2 isolated-world runtime evidence against the hostile synthetic page, and (2) the candidate's one-second callback wait does not cancel its outstanding DevTools request, so a bounded callback/shutdown lifecycle has not been demonstrated. The overlay cannot make those gaps safe. Do not test public Reddit or Bluesky pages until those prerequisites pass.

The next bounded package, if authorized at this review gate, should first resolve the isolated probe's callback ownership/lifecycle and obtain the synthetic isolation result. Only then build a separate native overlay prototype using local fixture views. No production feature implementation is included here.
