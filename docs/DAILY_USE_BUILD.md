# Polydeck+ daily-use Windows build

## Current local build

Build from the repository root with the pinned dependency lockfile:

```powershell
cargo build --locked
```

Executable path relative to the checkout:

```text
target\debug\polydeck-plus.exe
```

Run the ordinary application from the repository root:

```powershell
.\target\debug\polydeck-plus.exe
```

Do not pass Phase C/D test-profile or test-config arguments for daily use. A normal launch does not select the disposable fixture workspace or profile roots. This is an unsigned debug executable, not an installer or a production release. It expects Windows 11 and the installed WebView2 runtime. Portable packaging, signing, update handling, and installer behavior remain unvalidated.

## RC.2 owner review build

The unsigned 0.1.0-rc.2 executable is at `target\f7_3_rc2\release\polydeck-plus.exe`. Launch it directly for ordinary use:

```powershell
& '.\target\f7_3_rc2\release\polydeck-plus.exe'
```

For a synthetic review only, use `scripts\run_f7_3_rc2_review.ps1`. That script creates fresh disposable roots and local fixture pages; it is separate from the daily-use command.

## Local data and persistence

- Workspace names, column URLs/titles/order/widths/profile assignments, selected column, and theme are saved to `%LOCALAPPDATA%\PolydeckPlus\config\workspaces.json` using versioned local JSON and atomic replacement.
- Persistent WebView2 profile data is stored outside the repository at `%LOCALAPPDATA%\PolydeckPlus\phase-c\webview-data`. Profile assignments refer to stable shared site groups. Workspace deletion never deletes profile data.
- Credentials, cookies, and authentication tokens are not copied into the workspace JSON. Authentication is handled by each original website in its native WebView.
- The last active workspace is restored at startup. Inactive workspaces release their native WebViews and recreate them when selected; exact scroll-position restoration is not promised.
- Keep a user-controlled backup of the workspace JSON before manually editing it. Do not copy or export WebView2 profile contents.

## Manual D4 workflow validation

Use a normal Windows host session with internet access. The previous agent-side DNS/HTTPS probe was denied by the host environment; no network workaround or security-setting change is recommended.

1. Launch the executable with no arguments and verify the existing workspace opens. Do not reset the workspace or profile data.
2. Create a temporary workspace for the review. Ordinary workspaces now support up to eight columns; use horizontal navigation to reach columns outside the current viewport.
3. Use **Add column** → **Bluesky** for the main feed. Leave the default Bluesky session selected. Add a list and a custom feed by using their original Bluesky URLs in the editable URL field; keep each column's title distinct.
4. Add a **Reddit** home column and a subreddit column. Leave the default Reddit session selected for both.
5. Add a **Website** column with an arbitrary valid HTTP(S) URL. Choose Generic, Bluesky, or Reddit session only when that sharing behavior is intended.
6. If a sign-in is required, enter it directly into the original website yourself. Do not share credentials, cookies, tokens, or screenshots of personal feeds. Do not publish, comment, vote, react, or otherwise change an account.
7. Verify that scrolling and navigation in one column do not change another column. Switch workspaces, close Polydeck normally, restart it, and confirm the saved workspace/layout and site sessions remain available through the websites' ordinary UI.
8. Remove the temporary review workspace from the workspace manager when finished; confirm the deletion dialog. Its browser profiles and authenticated sessions remain intact.

If Windows host networking still prevents live sites from rendering, mark those checks pending and provide the observed provider/network message without bypassing a checkpoint.

## Bug reports

Report the build commit, Windows/WebView2 version, steps to reproduce, expected result, observed result, and whether the issue occurs in a local fixture or an ordinary site. For URLs, remove private paths, search terms, and query parameters before sharing. Use screenshots from local fixture content only. Never attach `workspaces.json` unless its URLs and workspace names have been reviewed and redacted; never attach the WebView2 profile directory, cookies, credentials, or tokens.
