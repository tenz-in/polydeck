# Phase H.1 — Final Polish

## Changes

- Set the Android adaptive launcher background to full-bleed brand navy (`#0B2F73`). Both `android:icon` and `android:roundIcon` reference the adaptive icon, whose foreground remains the generated Polydeck+ mark. Density-specific legacy launcher assets remain in place. The in-app logo is unchanged.
- Retained Shift+Mouse Wheel as the Windows navigation gesture. The native handler now subclasses discovered WebView2 child HWNDs as well as the host HWND, where the prior parent-only hook could miss wheel messages targeted to a child surface. Handled modified wheel messages are consumed once; ordinary wheel events pass to WebView2. No global input hook or Alt-wheel fallback was added.
- Applied the saved Light, Dark or System choice to Tauri's native window theme on the workspace and all existing owned WebviewWindows. New owned dialogs receive the same theme override. System uses Tauri's system-following mode; changes do not restart the app or replace native window controls.
- Windows version is `0.1.4`. Android version is `0.1.0-rc.3`, version code `3`; application ID and existing release signing identity are preserved.

## Verification

- **Automated:** Windows x86_64 MSVC `cargo check` passed. `cargo fmt --all -- --check`, `git diff --check`, and targeted web tests passed; the tests cover child-window hook registration and native theme propagation.
- **Automated:** `cargo test --offline --bin polydeck-plus` passed (77 tests); `node --test tests/web/*.test.cjs` passed (17 tests). The Windows release build and x86_64 MSVC `cargo check` passed. `cargo fmt --all -- --check` and `git diff --check` passed.
- **Automated/package:** Windows 0.1.4 release executable and portable ZIP were built under `target/windows_0_1_4/`. The executable PE subsystem is GUI (`2`). SHA-256: EXE `10041e2a2598efdd42bfb0ad106da950f54d367cc1d6e879782284c0e4efaa7c`; ZIP `6f4ddc63f568ee2694a2d3a7fa7e40ea25738060f7550a4895cd9760e3c4fcec`.
- **Automated/package:** signed Android `com.polydeck.plus` RC.3 APK built under `target/android_0_1_0_rc3/`, version code `3`, aligned and verified with APK Signature Scheme v2. Signer SHA-256 fingerprint `22626514f9a647455277ce33721c2babb6397d82ee8b1b83fcc3ea22d7241dd2` matches the existing RC.1/RC.2 release identity. Compiled resources resolve both `android:icon` and `android:roundIcon` to adaptive icons and use background `#0B2F73`. APK SHA-256: `8b014e11a67a3651aff66744e9396eda0512a52e224f7bca47d70fd43254033c`.
- **Runtime pending:** a visible launch of the packaged 0.1.4 GUI app could not be confirmed in the available desktop session. The native theme API wiring was checked in source and tests, but Light/Dark/System title bar appearance and dialog rendering were not visually verified in the packaged app.
- **Not verified with physical input:** the available desktop input API can scroll and click but cannot send a mouse-wheel event with Shift held. Therefore Shift+wheel has not been declared resolved from synthetic checks. Product Owner packaged-app testing remains the final verification for website and shell input routing, duplicate navigation and unchanged ordinary scrolling.
- **Not verified on an Android launcher:** the emulator/ADB environment previously could not reach the running AVD. The updated adaptive XML and color are included in the built APK; visual launcher-mask/cache behavior remains for Product Owner device confirmation. After updating the app, refresh the launcher or remove/re-add the icon only if the OEM launcher continues showing a cached asset; do not clear app data.

## Release artifacts

No public release or tag is created. Build outputs are ignored machine-local files and are not committed.

## Remaining limitation

The implementation is ready for final Product Owner acceptance. Real Shift+wheel input on a packaged Windows app, a visible packaged Windows GUI launch/theme review, and visual Android launcher rendering still require a physical or controllable device test; none is represented as an agent-verified pass. The unavailable Shift+wheel injection is a tool limitation, not an application test failure. Android launcher cache behavior can vary by launcher; the APK contains the updated adaptive background resource.
