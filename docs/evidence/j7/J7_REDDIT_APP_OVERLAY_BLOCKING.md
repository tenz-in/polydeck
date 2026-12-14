# J7 — Cross-Platform Reddit App Overlay Blocking

## Implementation

Polydeck+ already applies its bounded EasyList cosmetic stylesheet under the existing Block Ads policy. Windows obtains selectors through `src/adblock_filter.rs` and updates the WebView2 document using the existing owned-style mechanism. Android has a separate `CosmeticOnly` engine in the JNI filter library and applies its CSS from the existing WebView page-finished callback. Android's `applyCosmeticFilters` now checks the callback URL both before evaluation and inside the fixed stylesheet wrapper, so a navigation race cannot carry a Reddit stylesheet into a later document.

The supplied fragment has `part` attributes on internal dialog pieces. This indicates a component/shadow-boundary risk, but the fragment does not include the custom-element host or prove whether the live component uses an open or closed shadow root. Normal document CSS cannot select descendants inside a shadow root. The new shared [`reddit_app_promo.css`](../../../resources/reddit_app_promo.css) therefore targets known Reddit promotional hosts/IDs and the exact `See Reddit in...` dialog label when rendered in light DOM. Hiding the promotional host removes its contained dialog and backdrop even when those are shadow-internal. It does not select generic `.dialog-overlay` or `role=dialog` elements.

Reddit can leave document scrolling locked while the app prompt is mounted. The stylesheet restores normal `overflow-y` and touch behavior only while one of the named app-promo hosts is present. The fixed selectors apply automatically if a matching host is inserted again; no page observer, scriptlet, content extraction, or website-specific interaction is used. The rules run only when the existing Block Ads cosmetic path is active, so global settings, column overrides and exact-origin exceptions retain their existing effect. EasyPrivacy remains network-only.

The selected host IDs are informed by current Reddit app-upsell reports in [uBlockOrigin/uAssets issue 33373](https://github.com/uBlockOrigin/uAssets/issues/33373). The product bundles base EasyList and EasyPrivacy, not the separate EasyList Annoyances list. The bundled EasyList snapshot has no matching app-upsell rule; EasyPrivacy is parsed for network rules only.

## Verification

- Windows cosmetic-policy regression: `cargo test --offline adblock_filter::tests::cosmetic_filtering_follows_block_ads_policy_and_origin_exceptions` — PASS. It verifies the Reddit-specific selectors appear only when Block Ads is enabled and are suppressed by the existing column policy and origin exception; unrelated origins do not receive the Reddit rules.
- Android native filter regression: `cargo test --manifest-path android/native-filter/Cargo.toml --offline bundled_easylist_supplies_reddit_cosmetic_rules` — PASS. Bundled EasyList still supplies bounded selectors; Reddit-specific rules are limited to Reddit hosts; the generic dialog/backdrop selectors are absent.
- `cargo fmt --all -- --check` — PASS.
- Android native Rust compiled for ARM64 and x86_64; `:app:compileDebugKotlin` — PASS. A release-variant Gradle compile hit the expected local-signing prerequisite, so the unsigned debug Kotlin task was used instead; no release artifact was created.
- A controlled HTML fixture is included at [`reddit_app_overlay_fixture.html`](reddit_app_overlay_fixture.html). It mounts the provided dialog fragment inside a shadow root, inserts and re-inserts the promo host, keeps an unrelated account dialog visible, and checks page scrolling. The local Edge headless command in this environment exited without producing a DOM dump, so browser-rendered fixture verification is **pending**.
- Live public Reddit was reachable through the text browser, but that rendering did not expose the reported app overlay. No claim of live overlay suppression or Windows/Android app runtime verification is made. No personal credentials were used.

## Remaining limitations and release handoff

- CSS cannot inspect closed shadow roots. The implementation hides known outer promo hosts; if Reddit changes the host names/IDs, the rule may need updating.
- The exact aria-label fallback only works when that dialog is in the document's light DOM. Host-level selectors cover the known shadow-contained variants.
- CSP or a WebView that blocks inline style insertion may prevent cosmetic rules from applying. No CSP bypass is attempted.
- Owner physical-device verification of the recurring overlay, scroll behavior, ordinary Reddit dialogs, and the existing exception setting remains pending.
- No release artifacts or versions were changed. J8/J9 release packaging should include these committed changes after its agreed validation.
