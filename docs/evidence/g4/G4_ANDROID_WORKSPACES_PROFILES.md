# G4 Android Workspaces & Browser Profiles

**Status:** Complete. Agent-verified runtime on `Polydeck_Phone` and `Polydeck_Tablet` (Android API 36), 2026-12-09.

## Implementation

- Workspaces can be created, renamed, selected and deleted from the compact application menu. Deleting a workspace requires confirmation, is unavailable when it is the last workspace, and removes only its saved layout. Browser profile catalog entries and their WebView storage are retained.
- Each workspace stores its own ordered column configuration, URL, title, width, profile assignment and selected column. Columns can be added, edited, duplicated, reordered and removed; capacity is capped at eight.
- Profiles have persistent identities. Default is protected; additional profiles can be created and assigned per column. Columns and workspaces assigned the same profile share its WebView context. Profile deletion remains deferred, as in Windows.
- Runtime support is detected through AndroidX WebKit `MULTI_PROFILE`. The tested API 36 image reports the feature available. The app does not imitate isolation when the feature is absent.
- Reassigning a profile reloads the column from its persisted URL if the live WebView URL is temporarily unavailable.

## Verification

Evidence classification: **agent-verified runtime**. Fresh `:app:assembleDebug` succeeded and that APK was installed and launched on both AVDs. Gradle emitted existing Android deprecation warnings only. The ordinary Gradle wrapper worked; no permanent build workaround was added.

| Workflow | Result |
|---|---|
| Workspace lifecycle | Created `G4Validation`, renamed it to `G4Renamed`, switched between it and `Personal`, and verified each workspace retained its separate layout. Active workspace and configuration restored after force-stop/cold launch. Confirmed deletion returned to `Personal` and preserved its three-column layout. |
| Column editing | Added a column, edited a custom title and fixture URL, duplicated it, moved it left and right, then removed the duplicate. Header title and column count/order reflected each change. |
| Persistent layout | Force-stop/cold launch restored the active workspace, edited title, URLs, column count and per-column profile assignment. |
| Shared profile context | Wrote marker `Alpha` to local storage and a cookie in controlled local debug fixture content in one Default-profile WebView. A second column on Default observed both values. |
| Isolated profile context | A column assigned to `G4Isolated` observed empty local storage and cookie while the Default-profile columns retained `Alpha`. This is genuine AndroidX profile isolation, not name-based simulation. |
| Profile persistence | After force-stop/cold launch, Default still contained `Alpha`, the isolated profile remained empty, and the column assignment remained `G4Isolated`. Workspace deletion retained the profile catalog and data. |
| Phone AVD | Fresh app launched and workspace/column/profile workflows above were exercised on `Polydeck_Phone` (API 36). |
| Tablet AVD | Fresh app launched on `Polydeck_Tablet` (API 36) with three side-by-side WebViews. The column-width slider changed the selected width from 560 dp to 626 dp; reset returned to its default. Screenshot: [tablet landscape](tablet-landscape-g4.png). |
| Capacity | Eight-column cap and guards for add/duplicate are present in source. Creating eight simultaneous WebViews was not exercised in this bounded run. |

The controlled fixture is debug-only at `android/app/src/debug/assets/profile-isolation-fixture.html` and is served using `WebViewAssetLoader` only by debuggable builds. It adds no network exception or release behavior.

## Limitations

- On Android versions/WebView providers without `MULTI_PROFILE`, true multi-profile isolation is unavailable; the runtime capability is surfaced and no fake isolation is offered. API 36 tested here supports it.
- Profile deletion is intentionally deferred. Workspace deletion does not delete profile identities, cookies or storage.
- The eight-WebView simultaneous runtime/resource case was not measured. The eight-column product cap is enforced in code.
- G3's intermittent tablet blank capture after theme changes remains documented in [G3.2 stability](../g3_1/G3_2_ANDROID_STABILITY.md). It was not persistent in the earlier investigation, and this G4 pass did not establish a new persistent rendering failure.

## G5 handoff

G4 is complete. Ready for G5 — Adblocker & Feed Rewind — under the existing roadmap and acceptance gates. Preserve Feed Rewind's fixed operation scope and the required review before any production external-page script integration.
