# J8 — Windows window state persistence

## Implementation

The Windows app now stores its main-window geometry in `window_state.json` beside (but separate from) `workspaces.json` under the existing Polydeck+ config directory. Width and height are saved in logical pixels; the top-left position is saved in physical desktop coordinates. Move, resize and close events persist state, including the maximized flag. Maximized bounds do not replace the last normal size and position, and minimized windows are not recorded as a launch state.

At startup, saved geometry is checked against currently available monitor work areas. Geometry on a connected display is retained when the title-bar area remains reachable. If its monitor was disconnected or the position is otherwise off-screen, the window is centered on the primary display and its size is constrained to that work area. Invalid dimensions fall back to sensible defaults. No workspace, profile or browser data format was changed, and no dependency was added.

## Verification

- `cargo fmt --check` — passed.
- `cargo test --locked window_state::tests --bin polydeck-plus` — 4 passed, including connected-monitor retention, disconnected-monitor fallback, invalid-size normalization, maximize preservation and save/reload overwrite.
- `cargo check --locked` and `cargo build --locked` — passed.
- The isolated app was launched with disposable `--phase-d-test-config-root` and `--phase-d-test-profile-root` directories. The agent UI bridge did not expose its native window, so interactive resize/move/maximize/restart acceptance remains pending owner runtime verification; no normal workspace or browser profile was used.

## Release coordination

This change does not alter the Windows or Android version. Include it with J7 in the Windows maintenance release packaging coordinated by J9. Android is unchanged.
