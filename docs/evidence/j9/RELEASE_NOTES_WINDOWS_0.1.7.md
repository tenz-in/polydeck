# Polydeck+ for Windows 0.1.7

Maintenance release. Polydeck+ for Windows is a portable application, not an installer. The executable is unsigned.

- Saves and restores the main window size, position and maximized state.
- Moves saved windows back into the current display work area when prior monitor geometry is no longer available.
- Includes the shared Reddit app-promotion filtering update under the existing Block Ads settings.
- Keeps the accepted workspaces, columns, profiles, appearance and browser behavior.

No workspace or browser-profile migration is required. The additional `config\window_state.json` file stores display geometry separately from workspace configuration.

## Requirements and installation

- Windows 11 x64 and Microsoft Edge WebView2 Evergreen Runtime.
- Download `polydeck-plus.exe` or `PolydeckPlus-0.1.7-win-x64.zip` from the [Windows 0.1.7 release](https://github.com/tenz-in/polydeck/releases/tag/windows-v0.1.7). The ZIP includes license notices and installation notes.
- Verify the downloaded file against `SHA256SUMS.txt`, extract the ZIP to a user-writable folder, and run `polydeck-plus.exe`. This is a portable package; no installer is provided.
- To update, close Polydeck+ and replace the portable files. Keep `%LOCALAPPDATA%\PolydeckPlus` intact to retain workspaces, settings, profiles and website sessions.

## Verification notes

The build, packaging, checksums and GUI-subsystem executable are verified. Automated tests cover saved geometry, maximize state and off-screen recovery. Interactive resize/move/maximize/restart checks and live Reddit promo-overlay behavior have not yet been confirmed in everyday use.

Windows modifier-wheel column navigation remains deferred as an optional future enhancement.
