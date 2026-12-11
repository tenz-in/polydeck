# Polydeck+ for Windows 0.1.6

Maintenance release. Polydeck+ for Windows is a portable application, not an installer. The executable is unsigned.

- Removed experimental modifier-wheel interception that could not reliably receive input from native WebView2 content.
- Restored normal native wheel-message routing so website scrolling is not intercepted by the application.
- Retained existing horizontal workspace navigation and all other accepted functionality.
- Modifier-wheel column navigation is deferred as an optional future enhancement.

No configuration, workspace, browser-profile, or authentication data migration is required.

## Requirements and installation

- Windows 11 x64 and Microsoft Edge WebView2 Evergreen Runtime.
- Download either `polydeck-plus.exe` or the portable ZIP. The ZIP includes the license and third-party notices. Verify the download with `SHA256SUMS.txt`.
- Extract the ZIP to a user-writable folder and run `polydeck-plus.exe`. Windows may show an unsigned-publisher warning.
- To update, close Polydeck+, then replace the portable files. Keep `%LOCALAPPDATA%\PolydeckPlus` intact to retain workspaces, settings, browser profiles and website sessions.

## Known limitations

- There is no installer, automatic updater, or Microsoft Store distribution.
- Website compatibility and authentication depend on the installed WebView2 runtime and individual sites.
- Modifier-wheel column navigation is deferred; ordinary wheel scrolling and existing horizontal workspace navigation remain available.
