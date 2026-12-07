# F4.1 native input probe

This is an isolated Windows-only Tauri/WebView2 experiment. It does not modify
the Polydeck application or its dependency graph. The window contains three
bundled synthetic local fixture WebViews, one explicitly selected disposable
WebView2 data root, and a native owner-window subclass that records only wheel
message counts and Alt state.

Build and run from the repository root:

```powershell
cargo build --offline --release --manifest-path spikes/f4_1_input_probe/Cargo.toml --target-dir target/f4_1_input_probe
target/f4_1_input_probe/release/polydeck-f4-1-input-probe.exe --user-data-root target/f4_1_disposable
```

The application has no commands, remote origins, authentication, or site data.
Drag or resize the window to inspect the left and right partially offscreen
fixture columns. Scroll vertically over one view: only that view should scroll.
The native-window caption displays wheel events that reached the owner HWND.
Close the window normally. Counts are written to
`target/f4_1_disposable/wheel-events.json`.

The generated report remains in `target/` (ignored by Git). Do not remove the
disposable profile directory until its WebView2 process family is confirmed
closed. The probe deliberately has no automatic profile-cleanup action.
