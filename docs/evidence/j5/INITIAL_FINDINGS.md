# J5 Initial Wheel Routing Findings

## Evidence

- **Source review:** Windows 0.1.5 enumerates WebView2 descendants once when each Tauri view is created and tries to attach `SetWindowSubclass` to each. Several registration results were discarded. The callback handles every `WM_MOUSEHWHEEL` as column navigation, regardless of whether Shift or Alt is down; it handles vertical `WM_MOUSEWHEEL` only when `MK_SHIFT` is set. Alt is not currently handled.
- **Agent runtime, diagnostic build:** On the tested setup, each website view's `Chrome_WidgetWin_0` candidate accepted the subclass, while nested `Chrome_WidgetWin_1` and `Chrome_RenderWidgetHostHWND` candidates returned failure. The application-local callback recorded no wheel event while a plain injected wheel over website content visibly scrolled that content. A cursor-window probe over the website surface identified `Chrome_RenderWidgetHostHWND`, matching a candidate that rejected subclassing. The probe is not proof by itself of which HWND received a particular dispatched message.
- **Physical input:** Shift+wheel and Alt+wheel with a physical mouse have not been tested in this environment. Shell wheel input has not yet been tested.

## Current conclusion

The prior approach depends on one-time subclass registrations, and the runtime evidence shows that the nested WebView2 HWNDs that matter for website input reject those registrations. This explains why the current callback does not observe ordinary website wheel traffic in the tested run. The exact native route of physical modifier-wheel messages, and whether the shell differs, still require the owner's trace. No production shortcut change is justified yet.

The diagnostic build keeps existing navigation behavior unchanged. Its fixed temp log is opt-in, contains only installation candidates and wheel routing metadata, and is capped at 1 MiB. It does not log URLs, website text, pointer coordinates, credentials, or unrelated keyboard input.

## Status

The Windows 0.1.6 fix and release artifacts are **pending physical input evidence**. Use `WHEEL_DIAGNOSTIC_TEST.md`, then return the sanitized `%TEMP%\PolydeckPlus-wheel-input.log` and note which gestures visibly changed columns. No claim of modifier-wheel resolution is made.
