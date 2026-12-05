# Phase C runtime validation — 2026-12-05

> **Status update:** This is the original runtime ledger. Later evidence supersedes its shutdown, external-origin security, and benchmark status rows. Use the [final blocker follow-up ledger](phase-c-final-blocker-followup-2026-12-05.md) for the current Phase C assessment.

## Privacy and environment

Windows 11 host, Tauri Phase C build, Windows WebView2 runtime. The relocated WebView2 data directory outside the repository was used. The tests did not inspect credentials, cookies or tokens. No social account was modified. The only committed screenshot shows local controlled fixtures, not a personal feed.

## Results

| Area | Result | Evidence and limits |
|---|---|---|
| Profile relocation | **PASS** | The app used its relocated persistent WebView2 profile and restored authenticated Bluesky and Reddit sessions after restart. |
| Bluesky main feed | **PASS** | Authenticated main timeline rendered in a native WebView. |
| Bluesky user lists | **PASS** | Two saved lists rendered; two Bluesky columns shared the persistent profile/session. |
| Bluesky custom feed timeline | **PENDING** | The feed catalogue was visible, but a custom-feed timeline was not independently opened and checked. |
| Reddit personal home feed | **PASS** | Authenticated personal home feed rendered. |
| Reddit community | **PASS** | `/r/technology/` rendered in its own native WebView. |
| Independent column behavior | **PASS** | Navigation and scrolling in the Bluesky and Reddit views proceeded independently. No post, comment, vote or reaction was submitted. |
| Shared/isolated WebView profile behavior | **PASS** | Controlled localStorage markers were shared by A/B and isolated from C/D; markers persisted across restart. This storage check supplements, but does not replace, the authenticated-session observation. |
| Native lifecycle soak | **PASS** | 25 close/restore cycles and 50 reorder calls completed in 11.711 seconds. All native calls returned before their 8-second deadlines. |
| Focus and keyboard input | **PASS, limited** | A focused local fixture field accepted typed text. Cross-view focus, shortcuts and sustained input remain unverified. |
| Narrow layout breakpoint | **PASS, limited** | At a 416 logical-pixel window width, the shell selected one focused view. Daily-use narrow-column readability, wider narrow layouts and repeated resize transitions remain pending. |
| Local fixture capability denial | **PASS, controlled** | Each site-labeled fixture denied all four registered shell commands. No command was added to remote WebViews. |
| Local shell external navigation guard | **PASS, controlled** | The external-navigation probe was cancelled while the privileged local shell remained on its exact local origin. |
| External-origin negative security tests | **PENDING** | Remote-origin attempts against command, popup and permission capabilities were not injected because doing so would require test instrumentation with elevated access. Controlled local-fixture results do not prove this case. |
| Popup, permission and local-resource restrictions | **PASS, controlled fixture only** | Fixture popup returned no window, geolocation was denied and `file:` navigation did not replace the fixture. External-origin variants remain pending. |
| Generic authenticated website session persistence | **PENDING** | No unrelated ordinary website account was used. |
| DNS/HTTPS | **PASS, tested paths** | Host DNS/HTTPS resolved successfully; the host-loaded Bluesky and Reddit WebViews rendered after launching outside the restricted execution path. No DNS, proxy or security configuration was changed. |
| PowerShell benchmark syntax | **PASS** | The repaired runner parsed without errors. |
| Rust formatting, tests and compile check | **PASS** | `cargo fmt -- --check`, `cargo test --locked` (4 passed) and `cargo check --locked` succeeded. |
| Reduced comparative benchmark | **INCONCLUSIVE** | One 1-view Polydeck fixture workload produced ten valid process-tree samples. Edge ordinary tabs/windows and the 2/4-view cases did not complete. No comparison is claimed. |
| Graceful process cleanup | **FAIL** | After the measured Polydeck window closed, its verified process remained alive beyond 30 seconds. A graceful close request removed the top-level window but did not exit the process. No forced termination was used; further application launches were stopped. |
| Lifecycle memory-growth monitor | **PENDING** | The dedicated 60-second monitor was not run alongside the 25-cycle soak. |
| Long-duration stability | **PENDING / deferred** | The approved exhaustive run remains outstanding. |
| Repository screenshot | **PASS** | [Four-column fixture screenshot](phase-c-fixture-four-column.jpg) contains no authenticated web content. |

## Reduced single-view sample

The runner used a 5-second settle and ten one-second samples. The native title verified one configured and visible Polydeck view. Root PID/path and the recursive process family were verified before recording:

- Attributed process count: 17
- Mean private bytes: 391,466,598
- Peak private bytes: 404,602,880
- Mean working set: 981,585,920
- Start-to-end private-memory change: −15,769,600 bytes
- Reported average CPU across all cores: 0%
- Process cleanup: **FAIL**

Because process cleanup failed and no Edge comparison exists, this is a partial diagnostic sample only. It must not be used to rank Polydeck against Edge or infer performance for authenticated sites.

## Exit assessment

**Technical GO: NO-GO.** The app supports native multi-view rendering, profile separation, session persistence for the tested social sites and the 25-cycle child lifecycle soak. Process shutdown failed in the reduced benchmark, and external-origin negative security validation is pending.

**Product GO: NO-GO / pending.** Bluesky main feed, two lists, Reddit home feed and a subreddit were usable. Custom-feed validation, ordinary website authentication and daily-use narrow-column usability remain pending.

These findings do not establish that Tauri must be replaced. Phase D remains unauthorized pending review and explicit approval.
