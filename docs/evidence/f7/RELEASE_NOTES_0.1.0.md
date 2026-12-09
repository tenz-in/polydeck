# Polydeck+ 0.1.0 — Windows initial feature set

This is the locally prepared Windows package corresponding to the owner-approved RC.3 feature set. It is not a public GitHub release, is not signed, and does not imply that all technical or product acceptance gates have passed.

## Included

- Independent native website columns for Bluesky, Reddit, and generic URLs.
- Local workspaces, persistent browser-profile selection, column layout/reordering, horizontal workspace navigation, and focus mode.
- Native menus and owned dialogs.
- Optional local ad/tracker filtering, disabled by default, with local filter-list handling.
- User-triggered bounded Feed Rewind.
- Protected Default browser profile on fresh configuration; existing profile IDs/storage mappings remain compatible.

## Deferred or unavailable

- RSS/Atom remains disabled.
- Persistent semantic reading position, profile deletion, nested-container Rewind, modifier-wheel horizontal navigation, and additional startup optimization remain deferred.
- No social APIs, scraping, backend, synchronization, cloud service, dedicated publishing, or application auto-updater.

## Known acceptance limitations

- The historical ten-launch cold-start target (median ≤4,000 ms) remains unmet by the available seven-sample result: median 8,619 ms.
- Active CPU and equivalent Microsoft Edge comparison remain pending.
- Full WebView2 process-family shutdown and duplicate-instance runtime gates remain pending/inconclusive.
- Eight-view performance, stability, DPI, full geometry and persistence gates remain pending.
- Authenticated Bluesky/Reddit restart persistence, Bluesky custom feeds and ordinary-site authentication remain pending.
- Fresh dependency advisory results and clean isolated installer validation remain pending.

See [F7.5 Windows final acceptance](F7_5_WINDOWS_FINAL_ACCEPTANCE.md), [Windows installation and data guidance](../../WINDOWS_INSTALLATION_AND_DATA.md), and the [consolidated acceptance ledger](../f4/ACCEPTANCE_LEDGER.md).
