# J5 Windows Wheel Routing Findings

## Investigation record

- **Source review:** Windows 0.1.5 installed a one-time `SetWindowSubclass` callback on the Tauri/WebView2 parent and enumerated descendants at WebView creation. The callback consumed every `WM_MOUSEHWHEEL` without checking modifiers, and handled `WM_MOUSEWHEEL` only when the Shift flag was present. It did not handle Alt.
- **Agent runtime, diagnostic build:** The outer `Chrome_WidgetWin_0` accepted the subclass. Nested `Chrome_WidgetWin_1` and `Chrome_RenderWidgetHostHWND` candidates rejected it. A plain injected wheel visibly scrolled website content, but the app-local subclass recorded no wheel event. A cursor-window probe over website content found `Chrome_RenderWidgetHostHWND`, consistent with the failed registration.
- **Owner-provided trace:** The returned `PolydeckPlus-wheel-input.log` contained startup/registration records only and no actual wheel events. Physical Shift, Alt, and ordinary wheel input was not verified from this trace.
- **Unverified:** The exact physical wheel-message route on the owner's laptop, including shell input, was never established. No claim that a modifier-wheel shortcut worked is made.

## Owner decision and 0.1.6 disposition

The Product Owner deferred modifier-wheel navigation as an optional future enhancement because further development was not proportional to its practical benefit. Windows 0.1.6 removes the ineffective production wheel handlers and the associated diagnostic instrumentation. Normal website wheel scrolling and the existing horizontal workspace navigation remain. No cross-process or system-wide hooks are used.

The initial source/runtime findings and the owner-provided trace are retained here for history. The diagnostic procedure is retired; no further shortcut investigation or owner input is requested.
