# Windows Installation, Updates, and Local Data

## Supported starting point

The owner-approved initial feature set targets 64-bit Windows 11 and Microsoft Edge WebView2 Evergreen Runtime. Polydeck+ does not bundle WebView2. A portable executable can start only when a compatible runtime is already available. Windows may display a publisher warning because the application is unsigned; do not disable or bypass Windows protections.

The `0.1.0` executable and ZIP are locally prepared release artifacts. A public release/tag and a validated installer are not implied.

## Portable use

1. Obtain the ZIP from the project owner’s trusted distribution channel and verify its SHA-256 against the separately provided checksum for that exact package. The local F7.5 package has not been published as a GitHub release.
2. Extract the archive to a user-writable folder outside the repository build tree.
3. Launch `polydeck-plus.exe` normally. Do not pass test or fixture arguments.
4. To update manually, close Polydeck+ normally, keep the current local-data folders intact, then replace the executable/package with the next verified version.

The archive contains the application executable and licensing/attribution notices. There is no automatic application updater. No rollback or in-place update behavior has yet been validated by an installer test.

## Local data and privacy

Normal application data is stored under `%LOCALAPPDATA%\PolydeckPlus`:

- `config\workspaces.json` — workspaces, column URLs/titles/order/widths, selected state, theme and preferences. URLs and names can reveal personal interests.
- `config\browser-profiles.json` — profile labels and IDs.
- `phase-c\webview-data\` — WebView2 browser profiles, including login/session data, site storage and other sensitive browsing state.
- `config\filter-lists\` — filter-list metadata, validated generations and update status.

Polydeck+ does not require a Microsoft account and does not export website credentials, cookies or tokens. Do not include any of these directories in a public issue or repository.

## Backup and recovery

For a layout-only backup, close Polydeck+ normally and copy `config\workspaces.json` and `config\browser-profiles.json` to a private location. Keep the copy local and review workspace URLs before sharing it with anyone. Restore only while Polydeck+ is closed; retain a copy of the current files before replacing them.

The WebView2 profile directory is highly sensitive and is not a supported portable backup/export format. Polydeck+ provides no profile export or cross-device migration workflow. Do not copy, upload, inspect or place it in source control. If the application is removed or Windows is reinstalled, sites may require a new sign-in; verify access with each site’s normal interface.

## Installer status

The Tauri configuration targets a per-user NSIS installer and Microsoft’s WebView2 bootstrapper when the runtime is missing. Installation, upgrade, rollback and uninstall have not been validated in an isolated Windows installation environment. Until those checks pass, use the directly runnable ZIP if desired and preserve local data before replacing files. Do not assume uninstall will preserve or delete local data in a particular way.

## Release checksums

The final acceptance report records the exact executable and archive paths and SHA-256 values. Compare against that record only when the file is from the same commit/build; a mismatch means the artifact is not the documented build.
