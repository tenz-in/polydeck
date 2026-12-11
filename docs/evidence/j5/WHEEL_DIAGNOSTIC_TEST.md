# Windows J5 Wheel Input Diagnostic

This temporary diagnostic build is based on Windows 0.1.5 and leaves the existing shortcut behavior unchanged. Diagnostic capture is opt-in and application-local.

## Run

1. Extract `PolydeckPlus-Windows-J5-Wheel-Diagnostic.zip` to a normal local folder.
2. Start the application with `POLYDECK_WHEEL_DIAGNOSTICS=1` in its process environment. In a PowerShell opened in the extracted folder:

   ```powershell
   $env:POLYDECK_WHEEL_DIAGNOSTICS = '1'
   .\polydeck-plus.exe
   Remove-Item Env:POLYDECK_WHEEL_DIAGNOSTICS
   ```

   Or run `scripts/run_windows_j5_diagnostic.ps1` from the repository checkout.
3. In the app, try ordinary wheel, Shift+wheel and Alt+wheel over (a) the application shell and (b) actual website content. Do each direction a few times. Do not enter credentials or send the log elsewhere publicly.
4. Close the application. The trace is `%TEMP%\PolydeckPlus-wheel-input.log`.
5. Return only that log through the existing project conversation. It records window handles/classes, parent handles, wheel message kind/delta, Shift flags and Shift/Alt down state. It records no URLs, page text, coordinates, cookies, or other keyboard input.

Please report which gestures visibly changed columns, and whether ordinary wheel still scrolled the website. Handles are process-local and useful only to correlate the trace from this run.

## Interpreting the trace

- `install` and `subclass_candidate` lines show the child HWND hierarchy enumerated once when each Tauri WebView is created.
- `event` lines show messages that actually reached one of the subclassed HWNDs; `hwnd`, `parent`, and `class` identify the recipient.
- `shift_flag` is the Shift bit carried in the wheel message; `shift_down` and `alt_down` are the receiver thread's modifier state at dispatch.
- `current_handler` describes what the existing 0.1.5 handler does with the message, not a proposed fix.
- No event for an attempted gesture means the message did not reach the currently subclassed windows; compare installation candidates and app/surface under test.

The trace is intentionally not an input hook. It cannot observe messages routed to HWNDs outside this WebView subtree or diagnose a gesture that Windows/WebView2 consumes before dispatch to these subclass procedures.
