# F5.2C — Cosmetic Filtering Feasibility

**Baseline:** `c667f50`
**Status:** feasibility prototype prepared; architecture review gate pending
**Production changes:** none. The root application dependency graph, native callbacks, capabilities, filter settings and WebViews are unchanged.

## Findings

### Why sponsored feed cards remain visible

The production engine at this baseline parses filter lists with `RuleTypes::NetworkOnly` in `src/adblock_filter.rs`. This intentionally drops cosmetic rules. Network filtering can stop a separately requested ad resource, but it cannot hide a sponsored card already delivered as first-party feed content or rendered from an ordinary feed response. That is the leading architectural explanation for the reported Reddit sponsored cards.

The bundled EasyList snapshot also has Reddit cosmetic rules, and `adblock` 0.13.6's `url_cosmetic_resources("https://www.reddit.com/")` returned 435 hide selectors in the isolated release probe. It included selectors containing `promotedlink`, `data-faceplate-tracking-context`, `data-before-content`, and `shreddit-ad-post`. Thus those rules are not absent from the snapshot or the crate's URL query. Incomplete matching may still contribute if the current Reddit document uses different markup, but this study did not inspect a live Reddit DOM and cannot establish that. No public site was opened for this package.

**Assessment:** network-only filtering is sufficient to explain inline promotions remaining visible; the available evidence does not establish the behavior of Reddit's current live markup or rule effectiveness.

## adblock-rust 0.13.6 findings

The exact pinned engine already supports cosmetic rules. `FilterSet` can parse `RuleTypes::CosmeticOnly`; `Engine::url_cosmetic_resources` returns `hide_selectors`, `procedural_actions`, exceptions, scriptlet text and a generic-hide flag. `hide_selectors` are CSS selectors intended for `display:none!important`. The documented general-generic path additionally requires the caller to enumerate page classes/IDs and call `hidden_class_id_selectors` repeatedly. **That page enumeration is excluded** because it would collect page-derived content and conflict with the current scope.

The isolated probe consumed only `hide_selectors`; it discarded `procedural_actions`, `injected_script`, and generic class/ID scanning. The production blocker still uses only network rules.

The optional crate `css-validation` feature parses cosmetic selectors during list compilation using `cssparser`, `selectors`, and `precomputed-hash`. The pinned adblock manifest declares `cssparser = 0.35` and `selectors = 0.32` for this feature; those versions differ from the `cssparser 0.38` and `selectors 0.41` already present for other root graph dependencies. `precomputed-hash 0.1` is already resolved. A feature-expanded `cargo tree`/build could not be completed because the agent environment lacks the optional package downloads and DNS resolution for `static.crates.io` failed. The spike therefore did **not** enable this feature and adds no CSS-parser dependencies. Official crate documentation states that the feature rejects invalid CSS at list parse time ([adblock 0.13.6 crate docs](https://docs.rs/crate/adblock/0.13.6)).

The crate is MPL-2.0; EasyList content retains its existing attribution and list license notices. Enabling CSS validation would increase compile/package graph size and has a duplicate-version risk, but exact binary-size delta and a fresh advisory result remain **PENDING**. No new dependency was adopted.

## Isolated prototype

`spikes/f5_2c` is a separate Windows/Tauri executable with a dedicated profile at `target/f5_2c_cosmetic_build` and `target/f5_2c_cosmetic_probe/disposable_profile`. It has an empty Tauri command capability set, no page-to-host IPC, no public URLs, and no access to product configuration or browser profiles. Navigation is limited to the bundled `tauri.localhost` fixture. The executable is not part of the Polydeck app.

The release prototype compiles the bundled EasyList cosmetic rules for the Reddit URL to count and check relevant selectors. A separate two-rule synthetic list generates the CSS used by the fixture; this separation prevents EasyList's generic selectors from being applied to synthetic markup. Generated CSS is bounded to 200 rules, 32 KiB total, and 2 KiB per selector; it uses one fixed declaration (`display:none!important`) and rejects braces and semicolons in selector data. No filter-list scriptlet or procedural action is executed. The harness supports `--disable-css` to show the baseline fixture.

The bundled page has two static synthetic sponsored elements, a delayed element inserted after load, an ordinary visible item, and an element inside an open Shadow DOM. CSS selector matching is expected to hide the two static elements and delayed item. Document CSS cannot cross a Shadow DOM boundary, so its inner sponsored element is expected to remain visible. This demonstrates both the useful dynamic-CSS property and the platform boundary once the Windows runtime fixture is visually confirmed.

**Owner runtime status: PASS — synthetic WebView2 fixture.** The owner ran the fixture and reported these computed values: ordinary `block`; `promoted-static`, `promoted-attribute`, and delayed `promoted-dynamic` all `none`; `shadow-inner` `block`; `shadow-host` `block`. This confirms the intended CSS-only behavior for static and dynamically inserted synthetic content and the expected Shadow DOM limitation. No live Reddit page was involved. The earlier agent-side UI inspection timeout remains part of the history, but is superseded by this owner-executed fixture result. A disabled-CSS baseline comparison has not yet been recorded and remains **PENDING for F5.2D**.

Run from the repository root:

```powershell
cargo build --release --offline --manifest-path spikes/f5_2c/Cargo.toml --target-dir target/f5_2c_cosmetic_build
.\scripts\run_f5_2c_cosmetic_probe.ps1
# Baseline comparison with injection disabled:
.\scripts\run_f5_2c_cosmetic_probe.ps1 -DisableCosmeticCss
```

The probe does not change `LOCALAPPDATA`. It owns a separate WebView2 data directory under `target/f5_2c_cosmetic_probe/disposable_profile`. The app was left open after the UI inspection bridge timed out; close the uniquely titled probe window normally when convenient. No Polydeck product profile was opened or changed.

## Security and integration assessment

WebView2 has no direct host “insert CSS” API identified for this design. A native implementation would need a narrowly fixed script to append a stylesheet or use a post-document host execution path. WebView2's `AddScriptToExecuteOnDocumentCreated` runs for future top-level and child-frame navigations, completes asynchronously, and must be registered before relying on it. Microsoft warns that the same persistent script runs on every future navigation and that origin-sensitive scripts can expose application resources if not carefully gated ([WebView2 security guidance](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/security), [AddScriptToExecuteOnDocumentCreated API](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2)).

Any production exception should therefore be limited to the following and reviewed before implementation:

- Opt-in only; apply only when the effective ad-block setting is enabled. Tracker-blocking alone does not enable cosmetic rules.
- Respect the same per-column policy and exact-origin exception used by network filtering. Disabled or excepted origins receive no cosmetic rules and a reload removes the applied style.
- HTTPS external top-level documents only; no Polydeck shell, dialogs, local fixtures, error pages, or internal origins.
- Use one reviewed, fixed stylesheet-installation bootstrap and CSS data generated by the host from the activated list generation. Never execute `injected_script` or procedural actions, expose a host bridge, log page data, or scan DOM classes/IDs.
- Tie CSS to an exact navigation generation and validated origin. Recheck current `CoreWebView2.Source` before delivery/application; stale navigation results must be dropped. A persistent document-created script must self-gate by origin/generation and must not retain stale rules across a setting or exception change.
- Limit selectors, lengths, bytes and stylesheet insertion work; preserve a one-action declaration. Filter lists are remote content, not trusted code. Validate CSS syntax before activation if that optional dependency is approved; retain bundled/last-known-good rollback and a simple blocking-off recovery path.
- Test CSP, frames, page navigation races, exact-origin exceptions, dynamic DOM insertion, site breakage, CPU/style-recalc cost and stylesheet removal before enabling this in production.

CSS selectors apply to future matching nodes without walking the DOM or installing a mutation observer, which can cover dynamically appended feed items. CSS does not pierce open or closed Shadow DOM; it may match a shadow host but cannot hide an internal node. Virtualized feeds are only covered when their live elements match selectors; no scrolling, content extraction, or feed loading is introduced. CSP behavior of the installation technique, selector cost on real pages, and resistance to site-driven style removal remain unverified.

List rules can become stale, hide legitimate page elements, or stop matching after site redesigns. Recovery should be immediate: global/column disable, exact-origin exception, then reload. Existing settings remain disabled by default. No CSS should affect resource-request controls or imply broader real-site ad effectiveness.

The adblock parsing/matching core is Rust and can be compiled for non-Windows targets, but the current native injection path is WebView2-specific. Android WebView injection, lifecycle, CSP interaction and parity are **PENDING**; no Android work is authorized.

## Performance observations

Five release report-only samples are preserved in [raw measurements](F5_2C_COSMETIC_PROBE_SAMPLES.txt). Median values:

| Measurement | Result | Scope |
|---|---:|---|
| Cosmetic engine build from bundled EasyList | 21.417 ms | Isolated release process |
| Reddit URL-specific selector query | 112 µs | One first query per process |
| Synthetic fixture selector query | 241 µs | Separate two-rule test engine |
| Repeated Reddit selector query | 59.773 ms / 1,000 queries | Same warmed engine, ~60 µs/query |
| Synthetic output stylesheet | 103 bytes | Two controlled selectors |

These figures exclude WebView2 COM dispatch, stylesheet parse/style recalculation, page rendering, multiple WebViews, memory attribution and sustained CPU. They are exploratory measurements, not a production performance pass. The Reddit selector result includes the crate's applicable generic selectors; the prototype does not deliver those to a page.

### F5.2B performance verification (independent status)

The separate F5.2B requirement is already satisfied for the **matcher-only release comparison** at this baseline: five comparable release samples match the F5.2A workload; median p95 is 8 µs (7–8 µs range), all 2,048/2,048 synthetic decisions block, and the warmed p95 is 7 µs median. The historical debug-mode threshold failure is preserved and the 10 ms guard is optimized-build-only, not relaxed for release. See [F5.2B report](F5_2B_COMPATIBILITY_AND_UPDATES.md) and [samples](F5_2B_MATCHER_RELEASE_SAMPLES.txt). This does not close the still-pending production WebView2 callback, multi-view, memory, CPU, startup or shutdown performance criteria.

## Results matrix

| Check | Result | Evidence / limitation |
|---|---|---|
| Existing adblock 0.13.6 cosmetic API/source review | PASS | Pinned source + official docs |
| Reddit selectors present in bundled snapshot and returned by engine | PASS | Four named categories matched; 435 total selectors returned |
| Network-only architecture explains inline sponsored items | LIKELY / EVIDENCE-BASED | Cannot establish whether current live cards make separate requests; no live DOM accessed |
| CSS-only fixed declaration and isolated synthetic engine | PASS — source/automated | Three Rust tests pass; no production source or dependency changes |
| Windows/Tauri release prototype builds | PASS | `target/f5_2c_cosmetic_build/release/polydeck-f5-2c-cosmetic-probe.exe` |
| Enabled CSS rendered in WebView2; ordinary element remained visible; static and delayed synthetic sponsored elements hidden | PASS — owner-executed | Computed display values: ordinary `block`; static, attribute and delayed promoted elements `none` |
| Shadow DOM boundary confirmed | PASS — owner-executed | Internal matching element and host remained `block`, as expected for document-level CSS that does not pierce the shadow root |
| Disabled-CSS baseline comparison | PENDING — F5.2D | Not yet documented; keep distinct from the enabled fixture PASS |
| CSS-validation feature expanded dependency tree/build | PENDING — environment-blocked | Optional crates absent; crates.io DNS failed; production graph unchanged |
| Real-site Reddit compatibility/effectiveness | PENDING | Not authorized or attempted in this isolated package |
| CSP, navigation-race, exception removal, multi-view/style performance | PENDING | Requires focused later security/runtime validation |
| F5.2B matcher-only release performance verification | PASS | Five release samples; callback/multiview performance remains pending |

## Recommendation

**F5.2C recommendation: CONDITIONAL GO for architecture review only; NO production integration authorization.** Evidence supports a generic EasyList-driven CSS-only path as a plausible way to hide first-party sponsored cards, confirms relevant Reddit selectors exist in the bundled snapshot, and now includes owner-verified synthetic WebView2 rendering. Before production integration, the owner must explicitly approve the narrowly scoped CSS-only external-page exception, and the design review must settle origin/navigation-generation gating, stylesheet removal, CSS validation dependency handling, and the disabled-baseline comparison. Live Reddit effectiveness remains unproven. Keep cosmetics disabled/unimplemented in Polydeck until those gates pass.
