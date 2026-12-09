# Polydeck+ 0.1.0-rc.3

RC.3 establishes a platform-neutral browser profile baseline for Windows review.

## Changes

- New configuration starts with one protected persistent profile named **Default**.
- Bluesky, Reddit and generic website presets use Default; any existing profile can be assigned to any website column.
- The prior `generic` profile ID is reused so its WebView2 data identity is not relocated or reset.
- Existing shared, isolated and custom profile IDs remain stable. Legacy workspace assignments are retained, including recovery when an older workspace file exists without a saved profile catalog.
- Existing four-column default seeding and the owner-approved eight-column maximum remain unchanged.

No browser data is copied, merged, reset, inspected or deleted. RSS remains disabled. No public website or personal authentication profile was used for these changes.

## Review artifacts

- Executable: `target/f7_4_rc3/release/polydeck-plus.exe`
- Portable archive: `target/f7_4_rc3/PolydeckPlus-0.1.0-rc.3-win-x64.zip`
- SHA-256 values and disposable review instructions: [F7.4 profile report](F7_4_NEUTRAL_BROWSER_PROFILES.md)

This is an unsigned release candidate for owner review, not a public stable release. Full Technical GO and Product GO remain outstanding.
