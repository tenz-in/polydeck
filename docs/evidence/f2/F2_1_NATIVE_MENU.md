# F2.1 — Native Column Menu Spike

**Status:** F2.1 representative menu implementation ready for owner review. The owner approved conditional progression from F1 to F2 on 2026-12-07. Outstanding F1 acceptance criteria remain mandatory Windows release criteria; the original cold-start median target of 4,000 ms remains unmet. Full Technical GO and Product GO remain outstanding.

## Feasibility comparison

| Approach | Evidence for pinned stack | Stacking/readiness | Cost and decision |
|---|---|---|---|
| Tauri native context menu (Muda/Win32) | Tauri 2.13.0 exposes `Window::popup_menu_at`; coordinates are documented as relative to the window's top-left. Tauri menu items and menu events are stable APIs in the pinned dependency. Windows Muda backend uses a native Win32 context menu. | OS-owned menu is a native surface above sibling WebView2 child windows. It has no HTML document to initialize. Windows provides standard keyboard navigation, Escape and outside-click dismissal. | Recommended and implemented for one representative column menu. No additional dependency or WebView. Native Windows appearance is accepted for this stage. Logical positioning is passed to Tauri for DPI conversion; monitor-edge and mixed-DPI interaction still requires host validation. |
| Direct Win32 `TrackPopupMenu` | Supported Windows API, but app would own HWND retrieval, coordinates, DPI conversion, message delivery, focus and lifecycle directly. | Can be above WebView HWNDs but increases native code and edge cases. | Not selected because Tauri already wraps this operation. |
| Tauri owned popup window with another WebView | Previously tried in D6.2B–D6.2E. `766cddd` introduced the architecture; `8b09ca0` adjusted readiness. Owner observed blank white menus and later startup/interaction regressions. D6.2D/E recovery restored the expanded shell. The exact popup root cause was not established. | A separate native window stacked above sites, but the bundled WebView content was not reliably ready or interactive. | Rejected for F2.1. It is not reused. |
| Additional custom native HWND overlay controls | Possible using Windows APIs, but not provided as a narrow current Tauri menu abstraction. Requires custom rendering, keyboard/accessibility, DPI, monitor placement, lifecycle and event routing. | Native overlay can stack above WebViews. | More implementation risk and maintenance than the OS menu; not selected. |
| Expanded-shell panel | Existing implementation is runtime-usable and retained unchanged as fallback. | Above WebViews because it is part of the shell child WebView; it changes native geometry and consumes vertical reading area. | Recoverable fallback only when native menu invocation fails. |

## Implementation

The column overflow trigger invokes a new shell-only `open_column_menu` command. Rust validates the column identifier and anchor, builds a native menu with existing column operations, and calls the pinned Tauri `popup_menu_at` API. A Tauri menu event is parsed against an explicit action/profile allowlist, checked against current column state, then emitted only to the exact privileged `shell` WebView. Existing Rust commands perform the operation. External site WebViews receive no new capability and cannot launch the native menu or send its event.

The existing HTML `<details>` menu and expanded-shell geometry path remain in the bundled shell. If native menu creation/presentation returns an error, the UI opens that existing panel as fallback. No other menus were migrated in this package. RSS remains disabled.

The native menu requires no popup document, bundled popup resource, JavaScript bootstrap, popup CSP exception or readiness handshake. It does not call `set_shell_panel`; therefore the menu path does not request a layout change. The JS trigger restores focus to its summary after native dismissal. OS menu semantics handle Escape and outside click. User runtime testing is still needed to confirm these behaviors on the target host.

## Security and accessibility boundary

- Only the declared `workspace-shell` capability includes `open_column_menu`.
- The native menu callback accepts the `polydeck-column-menu` ID namespace and allowlisted action/profile values only.
- Callback delivery targets `EventTarget::webview("shell")`; it is not broadcast to external site WebViews.
- Before delivery, the selected stable column ID must still exist.
- The shell does not pass arbitrary URLs or commands through a native menu identifier; URL/title editing continues through existing local forms and validated commands.
- Keyboard order, standard menu dismissal, display-scale placement, active window focus, and screen-edge placement have source-level/native API support but remain pending interactive runtime acceptance.

## Test results

| Check | Result | Evidence |
|---|---|---|
| Menu action/profile allowlist and malformed ID rejection | PASS | Rust unit test covers accepted action/profile and rejects extra fields, unknown actions/profiles, and path-like IDs. |
| Application regression suite | PASS | `cargo test --locked --offline`: 23 application tests pass; fixture metrics binary test passes. |
| Formatting | PASS | `cargo fmt --all`. |
| Windows release build | PENDING at report drafting; path to be recorded after build | Build uses isolated `target/f2_1_release`. |
| Native menu renders above native website WebViews | PASS — disposable Windows runtime | Four-view controlled local fixture. Native menu visibly overlaid the WebView content. |
| Menu action operates a disposable column | PASS — disposable Windows runtime | “Focus column” changed the four-view layout to one focused fixture column; “Restore all columns” returned all four. No site account or external navigation was involved. |
| No workspace geometry displacement while menu is open | PASS — disposable Windows runtime | Before/during screenshots showed the shell headers and fixture content at the same vertical geometry; the menu overlaid the content instead of expanding the shell. |
| Escape and outside-click dismissal | PASS — disposable Windows runtime | Both dismissal paths closed the native menu. |
| Keyboard activation and focus return | PASS — disposable Windows runtime | Space after Escape reopened the same overflow menu, demonstrating focus returned to the trigger. |
| Window edge and display scaling | PASS — limited host case | At the host's current 150% Windows scaling, the rightmost column menu flipped left and remained fully visible inside the app window. Other scales and multi-monitor movement remain pending. |
| Startup, shutdown and disposable-profile regression after menu interaction | PASS — bounded fixture run; startup target not assessed here | Final rebuilt artifact launched four local fixture views to native-ready in 7,698.9 ms; after Alt+F4, the owned process family was absent at 1,469 ms, normal close/exit traces were recorded and disposable roots were cleaned. The startup result is a single disposable diagnostic sample, not a valid ten-sample F1 cold-start decision; the unchanged four-second median criterion remains unmet/outstanding. |
| RSS and personal profile behavior | NOT EXERCISED | RSS remains disabled; fixture used explicit disposable roots only. Owner authentication sessions and personal workspace configuration were not accessed. |
| Shell-only capability regression | PASS — source/config check | New command is present only in `workspace-shell`; emitted event targets only `shell`. External site capabilities are unchanged. |

## Review decision

The native OS menu is the smallest supported alternative to WebView popup windows and directly avoids their HTML readiness failure mode. The representative column menu passed the disposable Windows runtime checks above. The build is ready for owner review; F2.1 acceptance remains at the owner review gate. Multi-monitor placement, other display scales, and other shell menus are unverified and remain pending. The expanded-shell fallback remains available. No personal workspace/profile configuration is used by the fixture.

## Build under review

- Executable: `target/f2_1_release/release/polydeck-plus.exe`
- SHA-256: `2B7971DA69B488E3B5241FFFE68CC555A81E79E6A0F5A5B8042F3D53A8DE989E`
- Build: `cargo build --release --locked --offline --bin polydeck-plus --target-dir target/f2_1_release`
- Test command: `target/f2_1_release/release/phase_c_metrics.exe fixture target/f2_1_release/release/polydeck-plus.exe target/f2_1_release/release/f2_1_runtime.json`
- Runtime evidence: [fixture result](f2_1_runtime.json), [shutdown result](f2_1_runtime_shutdown.json), and [stage timing trace](f2_1_runtime_startup_stages.csv) were generated by the existing disposable fixture harness. The harness verified config/profile/cache/diagnostic roots and did not override `LOCALAPPDATA`; its normal-close path removed the temporary roots only after the owned process family exited.
