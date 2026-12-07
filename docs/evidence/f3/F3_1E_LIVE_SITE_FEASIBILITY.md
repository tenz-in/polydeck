# F3.1E — Restricted Bluesky and Reddit Live-Site Feasibility

**Baseline:** `c704729`
**Review result:** **INCONCLUSIVE — live anchor behavior was not reached.** Reddit was not probed because its current terms prohibit scraping without prior written consent.
**Production integration:** Not authorized. F3.2, F4 and F5 remain unstarted.

## Scope and privacy

The experiment extended the standalone F3.1D Tauri/WebView2 host probe. It used fresh PID/time-named WebView2 data directories below ignored `target/f3_1e/`, no Tauri commands, no configured capabilities, no DevTools listening port, and only the HTTPS `bsky.app` origin. It did not use the owner's application, Edge profile, authenticated profiles, or personal workspace. No credentials, cookies, feed text, post identifiers, screenshots, or browsing history were written to committed evidence.

The public route selected was the official Bluesky account profile (`/profile/bsky.app`). The harness would capture only one visible post permalink using bounded viewport hit-testing/ancestor traversal, validate it in Rust, retain it in process memory only, reload once, and attempt one bounded restore. It does not automate feed scrolling or content loading. A host-origin check runs before isolated-world evaluation.

## Provider restriction review

- **Bluesky:** its [Terms of Service](https://bsky.social/about/support/tos) say they apply to the Bluesky application, website and services and were last updated 14 August 2025. A text search of that terms page found no express “scrape” clause; that is not blanket permission for automated collection. The owner's narrow, read-only, one-visible-anchor authorization was treated as the limit. The approved public origin was not reached by the experimental WebView, so no Bluesky DOM or post identifier was inspected.
- **Reddit:** the current [User Agreement, section 7](https://redditinc.com/policies/user-agreement) prohibits accessing, searching or collecting service data except as permitted by the agreement or a separate agreement, and explicitly says scraping requires Reddit's prior written consent. The proposed probe programmatically reads a permalink from page DOM. To avoid an unapproved collection activity, no Reddit origin was opened and no Reddit data was inspected. Reddit testing is **NOT TESTED / BLOCKED pending prior written consent or another clearly permitted route**. This is a terms-based scope decision, not a technical failure.
- The reviewed [Reddit robots.txt](https://www.reddit.com/robots.txt) is scoped to crawlers and is not treated as permission to conduct this app's DOM probe. No request was made to a Reddit page.

## Runtime evidence

The agent executed the visible WebView2 probe three times with a fresh profile each time, using the explicit `--site=bluesky` mode. The first two stopped at the host-frame boundary, before `Page.createIsolatedWorld`, anchor capture, or any post-level DOM traversal. Source review then found that the harness reacted to a finished load without checking the callback's document URL. A guard was added to ignore non-Bluesky bootstrap events before querying WebView2. The third run still stopped at the frame check: Tauri's page-load callback URL passed the reviewed `https://bsky.app` origin check, while `Page.getFrameTree` reported a main-frame URL outside that origin. The harness intentionally does not log the frame URL, so the mismatch's exact host/path is unknown. This narrows the issue to disagreement or timing between the load callback and the CDP main-frame report; it does not establish whether the cause is a redirect, WebView2/Tauri frame state, or the environment.

| Attempt | Host-side result | Classification |
|---|---|---|
| Initial exact-route validation | Main-frame URL did not match the configured public-profile route | **INCONCLUSIVE**; no anchor read |
| Origin-only diagnostic configuration | Main-frame URL did not match the reviewed HTTPS `bsky.app` origin | **INCONCLUSIVE**; no anchor read |
| Page-load URL guard, then frame validation | Callback URL matched the reviewed `bsky.app` origin; CDP main-frame URL did not | **INCONCLUSIVE**; no anchor read; exact frame URL intentionally not logged |
| Post-level capture, reload, restore | Not reached | **PENDING** |

The frame URL was not logged, avoiding accidental collection of redirect or account context. The third disposable WebView2 profile also remains retained under ignored `target/f3_1e/`; process-family PID/creation-time attribution is unavailable, so no profile was removed. A post-run process-name query returned no matching harness/WebView2 process at that instant, but this is not sufficient family/creation-time evidence and cleanup remains **PENDING**. No live screenshot was captured.

After the external-mode changes, the synthetic WebView2 regression was rerun and **PASS**ed: item-040 restored after document navigation and seven prepended items; item-041 was visible next; isolated globals and shared DOM were as before. The native WebView controller was reused. The corrected harness passes `cargo check --offline` and `cargo fmt --check`. `cargo test` still defines zero Rust tests. The WebView2 process emitted the same non-fatal Chromium window-class unregister diagnostic during exit; the local fixture run returned code 0. The third live attempt also emitted that non-fatal diagnostic and exited with code 1 after the origin mismatch.

The sanitized [result summary](F3_1E_LIVE_RESULTS.json) contains statuses and booleans only. Raw target output and disposable profiles are not committed.

## Feed compatibility matrix

| Feed type | Stable anchor detectable | Same-document / reload / WebView recreation | Original context and older-content continuity | Adapter / status |
|---|---|---|---|---|
| Bluesky Following, chronological | **PENDING** — requires authenticated context | Not tested | Not tested | No adapter conclusion; product-critical test remains open |
| Bluesky public official-account profile | **INCONCLUSIVE** — approved origin gate failed before DOM access | Not tested | Not tested | No compatibility result |
| Bluesky custom feeds and lists | **PENDING** | Not tested | Not tested | Must be assessed separately; feed structures may differ |
| Reddit subreddit feeds | **NOT TESTED** — provider restriction | Not tested | Not tested | No adapter work authorized under current terms |
| Reddit home feed | **NOT TESTED** — provider restriction; would also require authentication | Not tested | Not tested | No adapter work authorized under current terms |
| Generic websites | **NOT TESTED** | Not tested | Not tested | F3.1D only proves synthetic fixture behavior |

No live result establishes that returning to a post exposes previously unseen older content. A matching permalink is an anchor, not read/unread state. Feed ordering and the meaning of “older” differ between chronological, ranked and personalized feeds. No automated loading, post enumeration, deduplication, or content-history collection was performed.

## Security and provider compatibility

- Host execution is through WebView2's in-process `ICoreWebView2.CallDevToolsProtocolMethod`; no remote-debugging TCP port is opened.
- The test harness has no registered application commands or Tauri capabilities. This does **not** prove remote-origin isolation in the production app: the Tauri internal transport symbol can exist, and no external document was evaluated.
- The host validates anchor shape, HTTPS host, exact post-permalink path form, identifier length and finite viewport ratio. DOM results remain hostile and shared with page script.
- The test uses a new disposable WebView2 data directory. It does not inspect any site's cookies or login state. The profile remained unauthenticated by construction; no login was attempted.
- Reddit's terms create an explicit blocker for DOM extraction. A separate agreement or prior written consent would be needed before any Reddit anchor experiment. robots.txt does not supersede that requirement.
- The unauthenticated Bluesky route was not reached, so there is no provider compatibility result. A future authorized test must stop on login challenges, route changes, throttling, or any request for security bypass; no user-agent spoofing, API, scraping, or account action is allowed.

## Proposed authenticated owner-side procedure

The public route result does not answer the product-critical Following-feed question. The current probe has **no interactive login mode**, so do not sign in through the automatic command below. For a later separately approved test, prepare a visible test-only harness mode with a unique, disposable WebView2 data directory and an explicit “Probe this page” host action. The owner would:

1. Launch that mode with the disposable profile and manually sign in only to a dedicated test account, if one is available and permitted. Credentials remain typed directly into the site's WebView and are never requested, observed, exported or logged by the harness.
2. Manually navigate to the Bluesky Following feed and place a post at the reading boundary; no account actions, automated scrolling or load-more actions.
3. Invoke one bounded capture, then test reload/restore and record booleans plus geometric error only. Do not save the permalink to disk or take screenshots of posts.
4. Close the test window normally; verify the owned process family is gone before removing the disposable profile.

This procedure requires a separate owner review of the interactive harness and authentication scope. It is not authorization to use an existing account/profile. Reddit remains excluded unless written consent or a permitted test route is established.

## Maintenance and Android portability

The F3.1D isolated-world and host-validation mechanism remains reusable, but external-site DOM selectors and URL patterns can drift and must be version-bounded. A Bluesky adapter would be site-specific; Reddit's separate terms risk makes an adapter inappropriate without permission. The host COM/CDP bridge and WebView2 lifecycle are Windows-only. Any later Android evaluation would need a separate platform bridge and runtime validation; no Android portability claim is made.

## Production architecture recommendation

**Option C — Bluesky-first, conditionally**, with generic pixel restoration only as a static-site fallback. Do not implement it yet. First reach the approved Bluesky origin in an isolated host run; then, if Following-feed semantics require authentication, obtain separate approval for the interactive disposable-account procedure. Keep Reddit and generic dynamic-feed support deferred unless permission and reliable evidence are obtained. If no stable permitted identifier is available in the Following feed, stop rather than weaken the no-scraping boundary.

## F3.1E decision

**GO/NO-GO:** **NO-GO for F3.2 implementation on current evidence; CONDITIONAL GO only for a revised, owner-reviewed Bluesky feasibility run.** The WebView2 origin boundary prevented the live probe from reaching site content, and Reddit's terms block the planned DOM read without written consent. The conditional proposal is not itself authorization to sign in or to probe Reddit. Full Technical GO and Product GO remain outstanding.

### Reproduction command for the unauthenticated public attempt

From the repository root on Windows:

```powershell
cargo run --offline --release --manifest-path .\spikes\f3_1d\wv2-host\Cargo.toml --target-dir .\target\f3_1e_wv2 -- --site=bluesky
```

This uses a fresh PID/time-named profile under `target\f3_1e\`. The recorded attempts did not reach the approved origin, so the expected result in this execution environment is `INCONCLUSIVE`; it does not ask for or use credentials. Do not remove the profile directory until its process family has been verified stopped.
