# Polydeck+ Phase C: Technical Spikes

## Current owner-approved decision — 2026-12-06

**Phase C: CLOSED — Conditional Technical GO.** This phase transition is an owner-approved sequencing decision based on demonstrated native multi-WebView architecture, security isolation, profile persistence, authenticated Bluesky/Reddit compatibility, lifecycle behavior, and fixture stability. **Full Technical GO is not claimed.** The cold-start, idle private-working-set, and active-CPU results are missing or invalid, and full comparative Edge benchmarking remains pending. These requirements and thresholds transfer to Phase D6 and remain mandatory for full Technical GO and before the final Phase D Product GO decision. Existing measurement utilities are retained; no further Phase C benchmark attempts are authorized or planned. The narrow spike toolbar overlap remains an unresolved Phase D1 UI issue, not a visual-fit pass. Phase D implementation waits for explicit approval of its detailed design and UI/UX direction.

The Phase C sections and status tables below are a chronological execution record. Their local PASS/PENDING snapshots remain intact as historical evidence; the owner-approved closure and linked latest evidence records above supersede stale statuses.

## Historical closure snapshot — 2026-12-05

The approved Phase C scope adjustment and final evidence are recorded in [Phase C Closure Review](PHASE_C_CLOSURE_REVIEW.md) and [the final validation ledger](evidence/phase-c-final-validation-2026-12-05.md). External HTTPS shared/isolated profile markers and representative independent scroll/keyboard focus passed. Previously validated lifecycle shutdown and two-hour fixture stability remain PASS. Window resize/narrow transition and the required cold-start, private-working-set and active-CPU thresholds remain **PENDING**; one initial metric attempt was **INCONCLUSIVE** because WebView2 setup timed out after the harness changed `LOCALAPPDATA`. The harness now supplies a disposable test profile root without overriding that variable, but valid measurements are not yet available. Technical GO is **NO-GO / incomplete**; no fallback is justified. Phase D design is conditional on Technical GO and is not issued here.

## Closure review snapshot — 2026-12-05

The final evidence assessment is recorded in [Phase C Closure Review](PHASE_C_CLOSURE_REVIEW.md). It supersedes earlier status snapshots below where evidence has since changed: the corrected nine-trial fixture shutdown matrix and two-hour fixture soak passed; authenticated Bluesky and Reddit sessions were manually confirmed after normal close/restart; no older Polydeck process remained during the final inspection. Direct external HTTPS cross-profile isolation, the private-working-set/cold-start/active-CPU thresholds, and remaining geometry checks are still pending. Technical GO remains **NO-GO / incomplete** under the original criteria. No fallback migration is demonstrated, and Phase D implementation remains unauthorized.

**Historical status snapshot (2026-12-05):** Phase C exit assessment was **Technical NO-GO / incomplete; Product GO pending**. The owner-approved conditional closure at the start of this document supersedes that phase status; original full Technical GO criteria remain pending as recorded.
**Started:** 2026-12-05

**Earlier verification session snapshot:** 2026-12-05. The relocated LocalAppData WebView2 profile reopened authenticated Bluesky and Reddit feeds after restart. Bluesky main feed and two saved lists rendered; Reddit home and `/r/technology/` rendered. Two Bluesky columns shared the same session; independent scroll and navigation were observed. The 25-cycle native close/restore soak and 50 reorder calls completed in 11.711 seconds with each native call below its 8-second deadline. A focused fixture input accepted keyboard text and the narrow-layout threshold selected one view. During benchmark cleanup, a verified Polydeck process remained alive after the top-level window disappeared; it is recorded as a shutdown **FAIL**. Later corrected shutdown evidence and the final account restart check are summarized above. No credentials, cookies or tokens were inspected or stored. See [runtime validation evidence](evidence/phase-c-runtime-validation-2026-12-05.md).

Phase C follows the approved sequence: first prove the local shell and remote-view capability boundary; then add native multi-view geometry and profile/session lifecycle; then run site smoke tests and a reduced Edge comparison. Every result below is scoped to the current spike build. Product GO and all Phase D criteria remain pending.

## C1 — Security boundary harness

### Implemented

- Rust/Tauri 2.13.0 application with Tauri's `unstable` Cargo feature, Wry 0.58.2, `tauri-build` 2.8.0, and `url` 2.5.7. `Cargo.lock` records the resolved graph. The local toolchain is Rust/Cargo 1.99.1 for `x86_64-pc-windows-msvc`.
- One native parent window, one local shell child, and one child with a separate `site-a` label. The child currently loads a bundled ACL test fixture; it does not represent an external website.
- The shell navigation callback accepts only the exact `https://tauri.localhost` origin. Its external-navigation probe attempts `https://example.org/`; the request is cancelled and the local shell stays loaded.
- One explicit capability targets only the `shell` WebView label. `AppManifest` generates permission identifier `allow-shell-probe` for Rust command `shell_probe`; the test fixture's same-origin attempt from `site-a` is rejected by Tauri's ACL.
- Child-view popups and permissions are denied. The fixture and its test-only local-origin exception must be removed before a functional product build.
- WebView2 data is written under ignored `target/phase-c/webview-data` because the host's sandboxed Tauri app-data path returns Windows `ACCESS_DENIED`. This is test-only storage; the approved app-local profile path is still pending validation outside this sandbox.

### C1 evidence

| Check | Result | Evidence / limitation |
|---|---|---|
| Pinned dependency graph and Windows target compile | **PASS** | `cargo check --locked` succeeded with Tauri 2.13.0, Wry 0.58.2, `tauri-build` 2.8.0, and `url` 2.5.7. |
| Native parent window and two child WebViews created | **PASS** | App launched; local shell and fixture are visible in the same native window. |
| Shell-only command available from shell | **PASS** | UI displayed `Local command allowed: shell capability active`. |
| Site-label command denied | **PASS** | Fixture displayed Tauri's denial for `shell_probe`, naming `webview "site-a"` and the only allowed label `shell`. |
| External navigation within privileged shell denied | **PASS** | UI attempted `https://example.org/`; shell remained at `https://tauri.localhost` and displayed the cancellation status. |
| External-origin denial | **PENDING** | The shell's external-navigation probe remained on `https://tauri.localhost`. Real sites still failed DNS resolution (`ERR_NAME_NOT_RESOLVED`), so an untrusted remote child could not be loaded for negative command probes. |
| WebView2 profile directory creation | **PARTIAL** | The Tauri app-data path under `%APPDATA%` failed with `ACCESS_DENIED`; the ignored workspace target directory works. Verify app-local storage in the normal non-sandboxed launch before treating persistence as passed. |

Screenshots were captured in the runtime review conversation, but PNG/JPEG files are not currently stored in the repository. Screenshot artifacts remain **PENDING**. The Windows Security dialog followed the un-mapped accessibility click; the subsequent screenshot-mapped tests proceeded after the user dismissed it.

## C2 — Native geometry and profile spike

### Implemented and observed

- One native parent window hosts a privileged local shell plus four native child WebViews, created through Tauri 2.13.0's `unstable` API.
- The shell applies 1/2/4 column bounds, supports selecting A–D, changes to one selected view below 900 logical pixels, and recomputes bounds on resize. Four simultaneous columns and switching between one, two, and four columns were observed in the desktop UI.
- Two stable `profile_identifier` values and a shared data directory are applied: A/B share one profile identifier; C/D share another. A localStorage marker written by the test fixture was visible to its profile mate and invisible to the other pair. The marker remained after an application restart.
- Each fixture reports that attempts to call all four registered shell commands were denied from the site label.
- HTTP(S) destination parsing rejects malformed, credential-bearing, and non-HTTP(S) URLs. The shell's navigation guard accepts only the exact HTTPS `tauri.localhost` origin. The test-only child fixture exception is limited to the exact route and default port.
- The spike now exposes shell-only close, async restore, and reorder-to-first controls for native children. Tauri 2.13.0 documents that `Window::add_child` can deadlock on Windows in synchronous commands or event handlers and recommends async commands or separate threads; `restore_site` is therefore async. [`Window::add_child`](https://docs.rs/tauri/2.13.0/tauri/window/struct.Window.html#method.add_child), [`WebviewBuilder`](https://docs.rs/tauri/2.13.0/tauri/webview/struct.WebviewBuilder.html#method.new), [`Webview::close`](https://docs.rs/tauri/2.13.0/tauri/webview/struct.Webview.html#method.close).

### C2 evidence and limits

| Check | Result | Evidence / limitation |
|---|---|---|
| Four native child views render together | **PASS** | UI screenshot captured; four controlled fixture cards shown in one parent window. |
| 1/2/4 column geometry and selected-view fallback | **PASS, limited** | UI changed among one, two, and four columns. A reproducible resize/DPI matrix was not run. |
| Shared vs isolated profile storage | **PASS, storage only** | Fixture localStorage marker visible in A/B and C/D pairs respectively. This is not proof that third-party authentication cookies or OAuth sessions behave identically. |
| Persistence across app restart | **PASS, storage only** | Same marker was observed after restarting the app. Authentication persistence remains pending. |
| Site labels denied shell commands | **PASS, controlled fixture** | All four fixture pages display denial for every registered command. Repeat against a real external origin remains pending. |
| Popup and permission denial | **PASS, controlled fixture only** | Runtime `window.open` returned no popup window and the CUA inventory showed none; geolocation was rejected without granting permission. Remote-origin behavior remains pending. |
| Add/remove/reorder implementation | **PASS, limited runtime** | A screenshot-mapped close/restore cycle for A completed and reported stable profile reuse; a screenshot-mapped reorder moved A to the first position. No deadlock occurred in this cycle. Repeated cycles remain pending. |
| Repeated create/destroy lifecycle | **PENDING** | One close/restore cycle ran. Repeated cycles and orphan checks remain unverified. Graceful parent-window close completed and the window disappeared from inventory. |
| Responsive resize and DPI | **PASS, limited** | Half-width snap drove the window below the 900 px breakpoint and showed only the selected A view; the 1-column control also updated status. Multi-monitor DPI and repeated resize transitions remain pending. |
| Focus and keyboard input | **PASS, limited** | A key entered the focused fixture input. Cross-view focus, shortcuts, and sustained input remain pending. |
| Popup, permission, and local-resource behavior | **PASS, controlled fixture only** | `window.open` returned no window and the window inventory showed no popup; geolocation rejected with `User denied Geolocation`; `file:` navigation did not replace the fixture. Repeat against an external HTTPS origin remains pending. |

Screenshots of the four-column fixture and profile/ACL results were captured in the review session. They are visible in the task conversation; the current capture path did not export image files into the repository. A fresh screenshot again shows four side-by-side native fixture cards with passing shared/isolated localStorage markers and denied shell-command probes. Export to the repository remains **PENDING**.

## C3 — Compatibility smoke and reduced benchmark

- Bluesky and Reddit navigation were attempted through the shell, but the UI action did not produce a verified remote page. The host previously returned `ERR_NAME_NOT_RESOLVED` for external domains. **Both provider smoke checks remain pending; no compatibility result is inferred.** No credentials were entered.
- A reproducible reduced memory comparison and raw snapshots are in [phase-c-benchmark.md](PHASE_C_BENCHMARK.md) and [phase-c-benchmark.csv](evidence/phase-c-benchmark.csv). It uses the same bundled fixture for Polydeck+ and Edge, with intended Edge tab and positioned-window cases. The tab count and simultaneous window visibility could not be verified; the visible-window row is excluded from conclusions.

The reduced run is a single short process-family snapshot, not a verified process-tree benchmark. The earlier exploratory Edge/browser family run occurred while system memory use was 85%; the latest rerun ran at approximately 76–78%. CPU sampling remains invalid.

## Remaining Phase C checks

- Repeated close/restore/reorder cycles, orphan checks, full resize/DPI/focus/z-order matrix.
- Cookie-based authentication sharing and persistence across restarts; OAuth behavior.
- Redirect, scheme, popup, and new-permission runtime checks against controlled and external HTTPS origins.
- Bluesky and Reddit anonymous smoke tests, then authenticated timeline/list/home-feed product tests only after Phase D authorization.
- Edge comparison for 1 and 2 views, cold/warm startup, reliable process-tree memory, CPU, responsiveness and stability using identical live URLs and equivalent authentication states. Current four-fixture memory snapshots do not satisfy those criteria.
- Two-hour stability test and provisional thresholds (cold start, idle memory, active CPU).
- Product GO is a separate Phase D gate and remains pending, including authenticated Bluesky lists/custom feeds and Reddit home feed.

## Status ledger for Phase C completion

| Area | Status | Current evidence / remaining work |
|---|---|---|
| Locked build and unit checks | **PASS** | `cargo fmt -- --check`, `cargo test --locked` (4/4), `cargo check --locked`, and `cargo build --locked` passed after gracefully closing the app. |
| Native four-view creation and controlled geometry | **PASS, limited** | Four native fixture children were observed together; a single close/restore cycle and reorder-to-first also passed. Repeated lifecycle and broader geometry/DPI tests remain pending. |
| Profile marker sharing/isolation and restart persistence | **PASS, storage only** | The current accessibility tree shows shared A/B and isolated C/D marker tests passing, including marker reuse across app restarts. This does not establish third-party cookie/OAuth behavior. |
| Close/restore/reorder, focus, keyboard, resize/narrow layout, shutdown | **PARTIAL** | One close/restore, reorder-to-first, half-width selected-view layout, keyboard input, and graceful shutdown passed. Repeated lifecycle, orphan detection beyond the immediate process inventory, and full resize/focus tests remain pending. |
| External-origin security negatives and popup/permission behavior | **PARTIAL** | Shell external navigation remained blocked; fixture popup, geolocation and `file:` probes were denied as expected. Remote-origin privilege-denial probes remain pending because DNS resolution failed. |
| Bluesky and Reddit compatibility | **PENDING** | No live remote page was verified in this session; no credentials entered. |
| Edge comparison and stability | **PENDING** | A fresh reduced run recorded Edge process-family snapshots for ordinary tabs (10 processes, 226.5 MiB) and requested positioned windows (30 processes, 656.8 MiB). Polydeck+ recorded zero processes/zero bytes, so its row is invalid. Process ancestry, live Edge tab/window configuration, simultaneous visibility, CPU, responsiveness, repetitions and stability remain unverified. |
| Repository screenshot artifacts | **PENDING** | Screenshots are visible in the review conversation but not yet exported under `docs/evidence/`. |

## Phase C exit assessment

| Technical GO outcome | Assessment |
|---|---|
| Native multi-WebView geometry and lifecycle work reliably | **PARTIAL** — four children render; one close/restore cycle, reorder-to-first, child input, narrow selected-view layout and graceful shutdown passed. Repeated lifecycle and full geometry/focus matrix remain unverified. |
| Shared and isolated browser profiles work correctly | **PARTIAL** — controlled localStorage markers show the intended sharing/isolation. Real browser authentication state has not been tested. |
| Authentication persists across application restarts | **PENDING** — the fixture marker persists; no real login or cookie session was tested. |
| Remote content is isolated from privileged capabilities | **PARTIAL** — shell-only command ACL passed in the controlled fixture, shell navigation was blocked, and popup/permission/local-resource behavior passed on the fixture. External-origin capability probes remain pending. |

**Technical GO: NOT PASSED. Phase D is not authorized.** The evidence supports that the pinned Tauri child-WebView APIs compile and render four controlled views, and a basic lifecycle cycle works. Repeated lifecycle and clean-shutdown validation, real authentication behavior, remote-origin security probes, a valid Polydeck+ benchmark row, and stability evidence are still missing. This is an evidence gap, not demonstrated architectural failure. No fallback trigger has been conclusively met; preserve the approved Tauri → Wry → direct WebView2 → Electron order for any approved continuation.

**Product GO: NOT ASSESSED.** Bluesky and Reddit compatibility and authenticated workflows were not verified. LinkedIn remains optional. The technical and product decision gates remain independent.

No RSS dependencies, social APIs, scraping, external backend, or website-integration code has been introduced. Phase C exit does not authorize Phase D; its GO/NO-GO gate remains closed until the pending technical evidence is reviewed.

## Blocker-resolution addendum — 2026-12-05

This addendum supersedes earlier Phase C statements that attributed the remote-site failures to host DNS. It does not change the approved Tauri architecture or Phase C scope.

### C-R1 — DNS and HTTPS diagnosis

| Surface | DNS | HTTPS | Result |
|---|---|---|---|
| Codex execution environment | `bsky.app`, `www.reddit.com` and `example.com` fail name resolution; `curl` exits with resolver error | Cannot establish HTTPS because resolution fails | **FAIL, environment-specific** |
| Windows host | The configured WLAN resolver returns addresses for all three hosts | Direct `curl` reaches HTTPS endpoints; Reddit and example.com returned successful responses. Bluesky rejected HEAD with 405, which still confirms DNS/TCP/TLS reached the service; no GET was needed for this diagnosis. | **PASS** |
| Microsoft Edge | `https://example.com/` rendered its expected page in an isolated task tab | Page rendered | **PASS** |
| Polydeck+ WebView2 | `https://example.com/` rendered in a child WebView | Page rendered | **PASS** |

Host inspection showed WLAN DNS configured through the local gateway and WinHTTP/WinINET proxy set to direct/no proxy. No DNS setting or security control was changed. This evidence locates the observed lookup failure in the Codex execution environment/sandbox. It does not prove that every proxy, firewall, or WebView2 networking configuration is correct; only the tested host and app HTTPS requests passed.

If the host-side path fails again, manually open `https://example.com/` in Edge and Polydeck, then in a normal host PowerShell run `Resolve-DnsName example.com` and `curl.exe -I https://example.com/`. Compare those two outcomes. Do not alter DNS or proxy settings as part of this diagnostic.

### C-R2 — process attribution and reduced benchmark

The initial zero-process comparison remains invalid. The runner now uses the verified Polydeck root PID/path and recursive parent-child tree. Edge's transient `Start-Process` launcher is separated from the browser root identified by its unique local DevTools port; CDP verifies actual page targets. Visible windows are enumerated across each owned process family. Paths and command lines are redacted from committed raw evidence; the script never reads user Edge profiles. PowerShell parsing is **PASS**.

One 1-view Polydeck fixture sample completed (5-second settle, ten one-second samples, 17 attributed processes). Mean private bytes were 391,466,598; peak 404,602,880; mean working set 981,585,920; sample-window memory change −15,769,600 bytes. The process family did not exit within the 30-second graceful cleanup window, so scenario cleanup is **FAIL** and the reduced comparison is **INCONCLUSIVE**. No Edge comparison row was completed, and no comparative performance conclusion is reported. Two Edge launch issues were isolated and repaired (transient launcher PID and graceful browser close through its test-only DevTools connection), but the full matrix was not rerun after the Polydeck shutdown failure.

### C-R3 — lifecycle, responsive layout and shutdown

| Check | Status | Evidence / limit |
|---|---|---|
| 25 close/restore cycles | **PASS** | All native calls returned within 8-second deadlines; total 11.711 seconds. |
| Reorder operations | **PASS** | Two reorder operations per cycle, 50 total. |
| Shared/isolated profile markers | **PASS** | A/B shared and C/D isolated markers survived application restart. |
| Focus and keyboard input | **PASS, limited** | Focused local fixture accepted `phase-c`; cross-view focus and sustained input remain pending. |
| Narrow breakpoint transition | **PASS, limited** | At 416 logical pixels the app selected the focused single view; daily-use width/usability and repeated transitions remain pending. |
| Graceful shutdown/process cleanup | **FAIL** | The benchmark's verified Polydeck process remained alive after its window disappeared and after a graceful close request. No force termination was used. Further app launches were stopped to avoid accumulating processes. |
| Memory growth during repeated operations | **PENDING** | The lifecycle monitor was not paired with the 25-cycle soak. |
| Two-hour stability run | **PENDING / deferred** | Not run; short soak does not substitute. |

### C-R4 — authenticated site compatibility and security

| Check | Status | Evidence / limit |
|---|---|---|
| Relocated persistent profile and session restoration | **PASS** | After restart, both websites displayed authenticated feeds from the user-approved WebView2 profile. No credentials, cookies or tokens were inspected. |
| Bluesky main feed | **PASS** | Main timeline loaded in the native WebView. |
| Bluesky saved lists | **PASS** | Two user lists rendered posts in separate native views sharing the Bluesky profile. |
| Bluesky custom feeds | **PENDING** | Feed catalog entries were visible; a custom-feed timeline was not separately confirmed. |
| Reddit personal home feed | **PASS** | Personalised home feed rendered. |
| Reddit community | **PASS** | `/r/technology/` rendered. |
| Independent navigation and scrolling | **PASS** | A Bluesky column and Reddit column navigated/scrolled independently. |
| Ordinary website auth persistence | **PENDING** | No unrelated ordinary website sign-in was tested. |
| External-origin command/permission/popup negatives | **PENDING** | Shell-only local fixture denies all registered commands; popup, geolocation and local-file restrictions are controlled-fixture evidence. Remote-origin injection was not added because it would require privileged test instrumentation. |
| Privileged-shell external navigation | **PASS, controlled** | The local shell's external navigation probe was cancelled and the shell remained on its local origin. |

### Current decision gates

| Gate | Status | Reason |
|---|---|---|
| Technical GO | **NO-GO** | Graceful process cleanup failed; external-origin negative security tests are pending. The result does not demonstrate a need to migrate from Tauri. |
| Product GO | **NO-GO / pending** | Bluesky main/lists and Reddit home/community work; custom feed confirmation, ordinary website authentication, and daily-use narrow-column usability remain pending. |

Phase D remains unauthorized. Continue only after review and explicit Phase D approval.

## C-F1–C-F5 follow-up — 2026-12-05

This follow-up supersedes earlier statements in this file that classified application shutdown as a demonstrated Tauri failure. See the detailed [final blocker evidence ledger](evidence/phase-c-final-blocker-followup-2026-12-05.md).

| Area | Current status | Latest evidence |
|---|---|---|
| Native close and process cleanup | **PASS, fixture scope** | Normal UI Alt+F4 exited one, two and four native fixture views. The corrected runner passed nine repeated 1/2/4 trials with matching `RunEvent::Exit` and process-family cleanup. The previous failure came from synthetic `SC_CLOSE` and stale descendant attribution after parent PID reuse. |
| External-origin security | **PASS, with one pending negative** | On `example.com`, shell command, popup and geolocation attempts were denied; navigation to the privileged shell origin and `file:` were blocked. Direct remote-origin cross-profile isolation remains pending. |
| Reduced Polydeck baseline | **PASS, not comparative** | Three trials each for 1/2/4 local fixture views. Mean process-family private bytes: 137.4, 169.9 and 251.2 MiB. Edge workloads were not safely instrumented, so no comparison is claimed. |
| Two-hour stability | **PASS, fixture scope** | 121 samples over 7,227.6 seconds; mean private memory 278,695,970 bytes, final decile 1,544,875 bytes below the first decile, mean idle CPU 0.0893% normalized by actual interval length and logical processors; normal close, process cleanup and `RunEvent::Exit` verified. |
| Compatibility | **PARTIAL** | Prior authenticated Bluesky main/list and Reddit home/community checks remain PASS. Bluesky custom-feed timeline, ordinary website authentication and daily-use narrow-column readability remain pending. |
| Decision gates | **Technical GO: NOT PASSED; Product GO: NO-GO / pending** | Stability passed for fixture content. Direct external-origin cross-profile isolation, authenticated live-site shutdown and cleanup of two older test windows remain pending. Product GO still needs Bluesky custom-feed timeline, ordinary site auth and narrow-column usability. No fallback migration is justified. |

The user's normal Edge profile was not attached to DevTools because that interface can inspect/control all authenticated tabs. The isolated Edge calibration profile was not taken past its first-run sign-in choice. No credentials, cookies, profiles or personal-feed screenshots were committed. Phase D implementation remains unauthorized.

## Approved Phase C closure update — 2026-12-05

The project owner approved moving full Edge comparison, exhaustive authenticated live-site performance, extended narrow-column daily-use testing, Bluesky custom-feed product acceptance, and broad ordinary-site authentication compatibility to Phase D. These remain pending. The core HTTPS shared/isolated marker, existing Bluesky/Reddit restart persistence, shell-only security boundary, lifecycle checks, geometry checks and local thresholds remain Phase C requirements. The profile marker probe passed; the local metric thresholds and full resize/narrow transition check did not complete. See the final validation ledger for exact scope and results.
