# F3.1C — Semantic Reading Anchor Runtime Proof of Concept

**Baseline:** `eeeca84ac2283679b8c254a8925310dc340af1d6`  
**Status:** Runtime proof not obtained; experiment remains **INCONCLUSIVE**.  
**Recommendation:** **NO-GO for a restricted live-site feasibility experiment** until the local isolated-world fixture suite completes. F3.2 remains unauthorized.

## Scope and evidence rules

This package is limited to a synthetic local feed, disposable browser profiles, loopback DevTools, and an isolated JavaScript context. No Polydeck production code, production dependencies, capabilities, user workspaces, authenticated sessions, Bluesky/Reddit pages, or personal browser profiles were accessed or changed.

Results are categorized as **PASS**, **FAIL**, **PENDING**, or **INCONCLUSIVE**. A process-launch failure is not evidence for or against the anchor algorithm. Browser-engine evidence is not WebView2-specific evidence.

## Bounded experiment implementation

The executable Node harness is [runner.mjs](../../../spikes/f3_1c/runner.mjs); its synthetic page is [feed.html](../../../spikes/f3_1b/fixtures/feed.html), and the isolated-world probe is [anchor_probe.js](../../../spikes/f3_1b/anchor_probe.js).

The probe now:

- Uses a fixed set of viewport hit-test points and a maximum 32-element ancestor walk to identify one item at the reading line; capture does not enumerate all feed posts.
- Searches at most 20,000 DOM elements, 500 article elements, and 256 nodes per candidate article during restore.
- Returns only a synthetic permalink, viewport fraction, and container kind. It does not read post text, author names, media, or page titles.
- Requires a bounded HTTPS fixture permalink, maximum identifier length 2,048 characters, and finite viewport fraction from 0 to 1. The host then accepts only the exact record schema and `https://fixture.invalid/posts/<synthetic-id>` route.
- Tracks a per-document input cancellation token for wheel, pointer, key, and touch events. The runner also applies a five-second CDP operation timeout and requests `Runtime.terminateExecution` on a stalled evaluation. These controls are source-level only until runtime tests pass.

The runner uses an isolated temporary user-data directory per session, binds its CDP listener to `127.0.0.1` on a dynamically chosen fixed port, and preserves generated profiles. It does not delete profiles or terminate a browser family when process-family cleanup cannot be verified. Synthetic anchor persistence is a small JSON file below ignored `target/f3_1c/`; it contains only a synthetic permalink and numeric viewport fraction.

## Launch diagnosis

The F3.1B attempts used `--remote-debugging-port=0` and observed the Edge root process exit before `DevToolsActivePort` appeared. F3.1C made a material launch change: it selected a free loopback port in advance, used the versioned Edge executable directly, enabled local stderr logging, and waited for `/json/version`.

| Attempt | Browser / configuration | Result |
|---|---|---|
| Earlier F3.1B | Edge, isolated user-data directory, headless, ephemeral port 0 | Root process exited code 0 before `DevToolsActivePort`; no scenario ran. |
| F3.1C diagnostic | Versioned Edge 158.0.4370.61, `--headless --dump-dom about:blank`, isolated user-data directory | Exit code 0; no DOM output or diagnostic text. |
| F3.1C corrected harness | Versioned Edge 158.0.4370.61, headless, isolated user-data directory, fixed loopback port, stderr logging | Root process exited code 0 before `/json/version`; output was empty. Profile retained. |
| F3.1C alternate engine | Installed Chrome, same fixed-port harness and local fixture | Exited with code `4294930433`; stderr reported the Crashpad pipe ended and “crash server failed to launch, self-terminating.” Profile retained. |

The evidence narrows the blocker to headless browser launch/debugging in this execution environment. It does not identify whether policy, process brokering, Crashpad, runtime configuration, or another host restriction is responsible. No security policy was changed, no sandbox was disabled, and no process was forcibly terminated. A Wv2-specific native test application was not built or run; WebView2 runtime compatibility remains **PENDING**.

## Scenario results

The runner is prepared to exercise a synthetic anchor across browser/document recreation, insertions above the anchor, bounded reorder/delete/virtualization cases, nested scrolling, delayed layout, limited incremental loading, ambiguous identifiers, malformed host results, navigation-generation invalidation, and cancellation. Because neither browser reached CDP, the runner did not invoke `Page.createIsolatedWorld` or execute any fixture scenario.

| Criterion | Result | Evidence |
|---|---|---|
| Runner and probe syntax | **PASS** | `node --check` succeeds for both JavaScript files. |
| Browser process startup / debugger endpoint | **INCONCLUSIVE** | Edge and Chrome attempts exited before a usable CDP session. |
| Capture a known synthetic item | **PENDING** | No JavaScript executed. |
| Persist anchor between sessions and restore after inserting new items above | **PENDING** | JSON persistence and test flow are implemented but unexecuted. |
| Same semantic item verified after restore | **PENDING** | No result to compare. |
| Geometric alignment measurement | **PENDING** | Runner records viewport-fraction error; no measurement exists. |
| Continue down to intended older content | **PENDING** | Synthetic expected neighbor check is implemented but unexecuted. |
| Delete, reorder, nested, delayed, virtualized, incremental, ambiguous cases | **PENDING** | No fixture scenario ran. |
| Synthetic host record validation | **PASS — host-only test** | `node spikes/f3_1c/runner.mjs --validate-only` accepted one valid fixture record and rejected all six malformed/untrusted records. No browser-derived result was tested. |
| Validation of actual page-derived result | **PENDING** | Browser suite did not reach CDP. |
| Navigation-generation invalidation | **PENDING** | Loader-ID guard exists; runtime suite did not exercise it. |
| Cancellation on input | **PENDING** | Probe listener and driver case are source-only; no event was tested. |
| Page/probe global separation and shared hostile DOM | **PENDING** | CDP isolated-world assertions were not executed. The shared-DOM risk remains documented. |
| Absence of privileged host commands | **PASS — harness design only** | Standalone browser fixture has no host command bridge. This does not prove anything about a production WebView2 integration. |
| WebView2-specific behavior | **PENDING** | No native WebView2 test application was built or executed. |
| Browser process-family cleanup/profile deletion | **PENDING** | Process-family query is unavailable here; all generated profiles were retained. |
| Privacy-safe screenshot | **PENDING / unavailable** | No browser content window or rendered fixture was available. |

## Security and execution-context interpretation

The code uses CDP `Page.createIsolatedWorld` and keeps the loopback endpoint on `127.0.0.1`. If it runs, separate JavaScript globals must be demonstrated by reciprocal marker checks. The fixture is intentionally hostile to the assumption that isolation protects the DOM: page code can mutate shared nodes and can influence any returned identifier. The host validator therefore treats every returned value as untrusted. Origin and loader identity must be rechecked around each operation; old contexts/results must be discarded after navigation. No fixture capability exposes an IPC command, and no remote page is used.

These are design properties and planned assertions, not runtime security passes. A CDP result still does not prove WebView2 support; CDP implementation/version behavior and Tauri's native callback path need a standalone Windows WebView2 experiment after the local engine harness can execute.

## Reproduction command for a normal Windows host

From the repository root in PowerShell:

```powershell
$env:POLYDECK_F3_BROWSER = 'C:\Program Files (x86)\Microsoft\Edge\Application\158.0.4370.61\msedge.exe'; node .\spikes\f3_1c\runner.mjs
```

The harness creates profiles only below ignored `target\f3_1c\`, never uses the normal Edge profile, and writes `results.json` on completion or `launch-failure.json` if browser startup fails. It intentionally retains the generated profiles pending verification that their process family has exited. A successful core result must show `semanticMatch: true`, `restoredSyntheticId` equal to `savedSyntheticId`, `nextOlderCorrect: true`, `secondDocumentLoaderChanged: true`, and measured `errorViewportHeights`; all additional scenario records must have their stated expected statuses. A successful Edge headless run proves Chromium-engine behavior only, not WebView2 compatibility.

## Decision

**NO-GO for a restricted live-site feasibility experiment at this review gate.** The crucial local proof—capture one semantic item, persist only its synthetic key and relative position, recreate the document, add items above it, restore the same item, then continue to older content—has not run. Isolated-world assertions, failure handling, geometry accuracy, cancellation, and WebView2-specific behavior are also unverified.

The next useful action is one owner-host run of the command above. If it fails on the ordinary Windows host, a separate minimal Rust/WebView2 fixture app should be considered only with a new bounded implementation task. Do not access Bluesky/Reddit or begin F3.2 until the local browser-engine suite passes and WebView2-specific isolation is reviewed. Full Technical GO and Product GO remain outstanding.
