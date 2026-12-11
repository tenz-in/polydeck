# J1/J2 Reliability Releases

## Changes

- Android persists the current WebView URL from native page-start and `doUpdateVisitedHistory` callbacks, including same-document history changes. The one Activity Back handler targets only the active WebView; phone navigation uses one toolbar and reuses the existing column actions. Android tablet layout is unchanged.
- Windows records URL changes from WebView2 `SourceChanged`, including SPA history changes, through a narrowly scoped shell command keyed by native view label. Workspace persistence continues through the existing atomic config writer. Windows modifier-wheel handling now recognizes `WM_MOUSEHWHEEL` as well as Shift-modified `WM_MOUSEWHEEL`; ordinary wheel events continue to WebView2.

## Artifacts

- Windows 0.1.5 EXE: `target/windows_0_1_5/release/polydeck-plus.exe`
- Windows portable ZIP: `target/windows_0_1_5/PolydeckPlus-0.1.5-win-x64.zip`
- Windows SHA-256: EXE `f9caf3ed9d89502222b9ba534ca8b6cd50ba08d68cd2b096040acc2f803f3376`; ZIP `cd1919708d5a1933d0f20254cbda1304245e434faee9aba0adcb5e9127f6c7f6`.
- Android 0.1.2, version code 6: `target/android_0_1_2/PolydeckPlus-0.1.2-android-arm64.apk`
- Android SHA-256: `79050e143ce27ddefc45f2502b960434a475c4242b1249051e9250aff9d8d2cc`.
- Android package ID `com.polydeck.plus`; signing certificate continuity verified against the established identity (SHA-256 `22626514f9a647455277ce33721c2babb6397d82ee8b1b83fcc3ea22d7241dd2`).

## Verification status

- Windows `cargo build --release --locked --offline` succeeded. Lockfile change is limited to the root package version 0.1.4 → 0.1.5.
- Android release build, package ID/version, APK alignment and signature verification succeeded. ADB server startup failed in the execution environment; emulator and physical-device verification remain pending owner testing.
- Windows SPA location persistence is wired to WebView2 `SourceChanged` and existing persisted workspace state. Runtime workspace restart validation remains pending.
- Windows shortcut handles the Win32 horizontal-wheel message and the existing frontend column-navigation command. Real wheel input in the packaged application could not be verified here; Product Owner verification remains pending. No global hook was added.

## Subsequent Windows 0.1.6 maintenance disposition

The J5 investigation later found that the one-time subclass attached to the outer WebView2 window but not nested renderer HWNDs; the owner-provided trace contained no wheel events, so physical modifier input remained unverified. At the Product Owner's direction, Windows 0.1.6 removes the ineffective wheel interception and diagnostic runtime code. Modifier-wheel navigation is deferred as an optional future enhancement. Ordinary wheel input and the existing horizontal workspace navigation remain. See [J5 findings](../j5/INITIAL_FINDINGS.md).
