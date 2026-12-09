# Polydeck+ 0.1.0-rc.1 — Windows Release Candidate

This is an unsigned review build for Windows 11 x64, not a stable release.

## Included

- Native multi-column Bluesky, Reddit and generic website browsing.
- Persistent shared/isolated website profiles and local workspaces.
- Unequal column sizing, horizontal workspace movement, native menus/dialogs and Focus mode.
- Optional, default-off ad/tracker filtering with manual and optional automatic filter-list updates.
- Bounded, explicit per-column Feed Rewind with four provisional intensities.

## Known limitations

- The ordinary column limit is four; eight-column mode is for isolated evaluation only.
- RSS is disabled. Semantic reading-position restoration is deferred.
- The four-second cold-start objective remains unmet; active CPU and equivalent Edge comparison remain pending.
- Full process cleanup, update/install/uninstall, login persistence, custom feeds, ordinary-site authentication, DPI and theme checks remain pending.
- Alt/Ctrl+wheel horizontal navigation is deferred. Rewind only handles root-document scrolling.
- Website compatibility and ad-block effectiveness are not universal.
- The installer was not built in this candidate environment. The direct executable and license-notice archive are available under `target/f7_2_rc`.
- The executable is unsigned and requires Microsoft Edge WebView2 Evergreen Runtime. The runtime is not bundled.

## Artifacts

- `target/f7_2_rc/release/polydeck-plus.exe`
- `target/f7_2_rc/PolydeckPlus-0.1.0-rc.1-win-x64.zip`

See [the F7.2 candidate report](F7_2_WINDOWS_RELEASE_CANDIDATE.md) for SHA-256 hashes, owner checklist and acceptance evidence.

No public release or stable tag has been published.
