# Third-party notices

## adblock-rust

Polydeck+ uses `adblock` 0.13.6 from [Brave's adblock-rust project](https://github.com/brave/adblock-rust), licensed under the Mozilla Public License 2.0. The license text is included at [resources/licenses/MPL-2.0.txt](resources/licenses/MPL-2.0.txt).

Polydeck+ uses the engine for optional network request filtering and for a narrowly bounded, filter-list-driven CSS hiding stylesheet. CSS rules are built only from supported EasyList hide selectors, have fixed `display:none!important` declarations and size/count limits, and do not run scriptlets or arbitrary JavaScript. The implementation applies conservative syntax restrictions but does not use a full CSS parser; this limitation is recorded in the F5 security evidence. It does not bypass a site's Content Security Policy.

## EasyList and EasyPrivacy data

The pinned EasyList and EasyPrivacy snapshots are separate data works. The optional manual and automatic list updater uses official upstream HTTPS sources, validates bounded metadata and content, and keeps a bundled fallback. HTTPS and local hashes do not provide an upstream cryptographic publisher signature. See [resources/filter_lists/NOTICE.md](resources/filter_lists/NOTICE.md) for provenance, attribution, hashes, and the CC BY-SA 3.0 licensing basis.
