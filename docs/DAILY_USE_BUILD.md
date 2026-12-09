# Polydeck+ Windows 0.1.0 local package

The owner approved the RC.3 feature set for personal Windows use. The local `0.1.0` package is a re-versioned build of that feature set; the binary has not received a separate owner runtime test. It is not a public release or a validated installer.

## Build and launch

From the repository root, rebuild the executable and portable archive with the pinned lockfile:

```powershell
.\scripts\build_f7_5_final.ps1
```

Executable path:

```text
target\f7_5_final\release\polydeck-plus.exe
```

Launch normally with no test arguments:

```powershell
& '.\target\f7_5_final\release\polydeck-plus.exe'
```

This is an unsigned Windows x64 executable. It expects Windows 11 and a usable Microsoft Edge WebView2 Runtime. Do not bypass Windows publisher/security warnings. There is no automatic application updater. NSIS packaging and isolated install/upgrade/uninstall behavior remain unvalidated.

## RC.3 synthetic review tooling

The owner-tested `0.1.0-rc.3` binary is retained at `target\f7_4_rc3\release\polydeck-plus.exe`. For synthetic profile-catalog testing only, use `scripts\run_f7_4_rc3_review.ps1`; it creates fresh disposable roots and local fixture pages. This is separate from the normal `0.1.0` launch.

## Local data and persistence

- Workspace names, column URLs/titles/order/widths/profile assignments, selected column, and theme are saved to `%LOCALAPPDATA%\PolydeckPlus\config\workspaces.json` using versioned local JSON and atomic replacement.
- Persistent WebView2 profile data is stored outside the repository at `%LOCALAPPDATA%\PolydeckPlus\phase-c\webview-data`. Fresh configurations have one protected **Default** profile, available to any website column. A workspace organizes columns; a browser profile selects the browser context they share. Workspace deletion never deletes profile data.
- Existing profile IDs and WebView2 storage identities remain unchanged. The existing `generic` profile becomes **Default** where possible; legacy `shared`, `isolated`, and custom profiles retain their names, IDs, storage paths, and workspace assignments. This migration changes catalog metadata only.
- Credentials, cookies, and authentication tokens are not copied into the workspace JSON. Authentication is handled by each original website in its native WebView.
- The last active workspace is restored at startup. Inactive workspaces release their native WebViews and recreate them when selected; exact scroll-position restoration is not promised.
- Keep a user-controlled backup of the workspace JSON before manually editing it. Do not copy or export WebView2 profile contents.

## Manual D4 workflow validation

Use a normal Windows host session with internet access. The previous agent-side DNS/HTTPS probe was denied by the host environment; no network workaround or security-setting change is recommended.

1. Launch the executable with no arguments and verify the existing workspace opens. Do not reset the workspace or profile data.
2. Create a temporary workspace for the review. Ordinary workspaces now support up to eight columns; use horizontal navigation to reach columns outside the current viewport.
3. Use **Add column** → **Bluesky** for the main feed. The **Default** browser profile is selected automatically. Add a list and a custom feed by using their original Bluesky URLs in the editable URL field; keep each column's title distinct.
4. Add a **Reddit** home column and a subreddit column. The same **Default** browser profile is selected for both, so the columns share that browser context.
5. Add a **Website** column with an arbitrary valid HTTP(S) URL. New columns also start with **Default**; choose another profile only when you want a separate browser context.
6. If a sign-in is required, enter it directly into the original website yourself. Do not share credentials, cookies, tokens, or screenshots of personal feeds. Do not publish, comment, vote, react, or otherwise change an account.
7. Verify that scrolling and navigation in one column do not change another column. Switch workspaces, close Polydeck normally, restart it, and confirm the saved workspace/layout and site sessions remain available through the websites' ordinary UI.
8. Remove the temporary review workspace from the workspace manager when finished; confirm the deletion dialog. Its browser profiles and authenticated sessions remain intact.

If Windows host networking still prevents live sites from rendering, mark those checks pending and provide the observed provider/network message without bypassing a checkpoint.

## Bug reports

Report the build commit, Windows/WebView2 version, steps to reproduce, expected result, observed result, and whether the issue occurs in a local fixture or an ordinary site. For URLs, remove private paths, search terms, and query parameters before sharing. Use screenshots from local fixture content only. Never attach `workspaces.json` unless its URLs and workspace names have been reviewed and redacted; never attach the WebView2 profile directory, cookies, credentials, or tokens.
