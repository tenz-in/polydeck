# Windows Installation, Updates, and Local Data

Polydeck+ Windows 0.1.7 is supplied as an unsigned 64-bit portable executable and ZIP. It requires Windows 11 and the Microsoft Edge WebView2 Evergreen Runtime. The application does not bundle WebView2, install a service, or update itself. Download the current package from the [Windows 0.1.7 GitHub release](https://github.com/tenz-in/polydeck/releases/tag/windows-v0.1.7).

## Install and update

1. Obtain the Windows 0.1.7 portable ZIP and its matching `SHA256SUMS.txt` from the GitHub release page.
2. Verify the ZIP's SHA-256 before extracting it to a user-writable directory outside the repository build tree.
3. Launch `polydeck-plus.exe` normally. Windows may show a publisher warning because this build is unsigned; follow your normal security policy.
4. To update, close Polydeck+ normally and replace the portable application files. Keep `%LOCALAPPDATA%\PolydeckPlus` unchanged.

No validated installer, automatic updater, rollback flow or uninstall behavior is provided in this release. The portable package is the supported distribution format.

## Local data and privacy

Normal app data is stored under `%LOCALAPPDATA%\PolydeckPlus`:

- `config\workspaces.json` — workspaces, columns, selected state, theme and preferences. URLs and names may reveal personal interests.
- `config\window_state.json` — main-window size, position and maximized state.
- `config\browser-profiles.json` — profile names and IDs.
- `phase-c\webview-data\` — WebView2 browser profiles, including sensitive login/session data and site storage.
- `config\filter-lists\` — filter-list metadata, validated generations and update status.

Websites handle their own authentication. Polydeck+ provides no account, cloud sync, supported browser-profile export or cross-device migration.

## Back up and recover

For a layout-only backup, close Polydeck+ and copy `config\workspaces.json` and `config\browser-profiles.json` to a private location. Review URLs before sharing those files. Restore only while the app is closed, keeping a private copy of the current files.

The WebView2 profile directory is sensitive and is not a supported backup/export format. Do not upload it, inspect its contents, or place it in source control. Removing the app or reinstalling Windows can require signing in to websites again.

## Known limitations

- Compatibility and authentication flows vary by website and WebView2 version.
- The Windows release executable is unsigned; do not bypass Windows protections.
- Installer, upgrade, rollback and uninstall behavior is not provided as an accepted workflow.
- Ad blocking and algorithmic content darkening can affect individual websites.
- Feed Rewind and scrolling controls may not observe nested website scroll containers.

For the Android and Windows release links, see the [README download section](../README.md#download). See the [Windows 0.1.7 release notes](evidence/j9/RELEASE_NOTES_WINDOWS_0.1.7.md) for this maintenance build and its verification limits.
