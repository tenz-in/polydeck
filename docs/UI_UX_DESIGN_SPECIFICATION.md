# Polydeck+ UI/UX Design Specification

**Scope:** Phase D1–D4 shell, column, workspace, and primary platform entry experiences
**Status:** D1 visual direction accepted; D2 and D3 owner-accepted; D4 implementation is in progress and stops at the functional/product review gate
**Platform:** Windows 11 desktop, Tauri 2.13.0, native WebView2
**Principles:** Content-first, reading-first, local-first, compact and restrained

## 1. Design intent

Polydeck+ gives native websites the largest practical portion of the window. The shell offers only workspace context and essential column controls. Its neutral surfaces, low-contrast dividers, small icons, and restrained accent should not compete with the rendered sites. Native site WebViews do not inherit or receive shell styles.

No frontend framework, icon package, font package, or new runtime dependency is used. Icons are small inline SVG symbols; typography uses the Windows Segoe UI family with system fallback.

## 2. Shell structure

```text
Windows native title bar (system controls; OS-managed height)
┌──────────────────────────────────────────────────────────────────┐
│ Polydeck+  Workspace ▾  │  +  Layout                         ⚙        │ 36 px
├──────────────────────────────────────────────────────────────────┤ 32 px
│ Column title   back forward reload   ⋯ │ Column title …          │
├──────────────────────────────────────────────────────────────────┤
│                                                                  │
│                Independent native website WebViews               │
│                                                                  │
└──────────────────────────────────────────────────────────────────┘
```

The in-app workspace row plus column row target 68 logical px total. A native Windows non-client title bar remains above that 68 px of application chrome and owns standard minimize/maximize/restore/close controls. The earlier frameless prototype was tested and its border resize drag landed in underlying native website content because child WebViews cover the frame hit area. D1 therefore restores native decorations. This adds OS-managed title-bar height beyond the 68 px application target, while retaining standard Windows resize, snap, system-menu, keyboard, and accessibility behavior without granting window APIs to the shell. When an in-shell panel opens, the local shell child temporarily grows to 470 px and moves site WebViews down; the 68 px layout is restored when it closes. The Add Column panel uses this space to keep URL, title, profile, and action controls visible. An in-shell panel is used instead of a browser top-layer modal because native sibling WebViews obscure that layer in this layout.

### Workspace/window bar

- App mark and Polydeck+ name.
- Workspace selector lists configured workspaces; the adjacent manager provides create, rename, duplicate, and confirmed delete actions.
- Add Column opens the compact D4 panel with Bluesky, Reddit, and Website starting options, editable URL/title, and a browser-profile selector. Layout controls retain the equal-width action.
- Settings opens an in-shell Light, Dark, and System theme panel.
- The native Windows title bar remains the drag region and provides native window controls.

### Column headers

- One header for each native view in wide mode, with a title, profile-group letter, active state, and compact menu.
- The active column has a tinted surface, bottom accent rule, `aria-current` state, and native focus through the existing select command.
- Column menus provide rename, validated HTTP(S) URL change, external browser, focus/restore, duplication, browser-profile assignment, and close. Back, forward, and reload act on the selected native column.
- Four columns remain the PoC maximum per workspace. Unequal resizing, equalize action, 4 px divider with 18 px hit target, and exact layout restore after focus mode are implemented in D2.

There is no permanent address field or navigation toolbar. URL change lives in the selected column's menu. There is no permanent sidebar.

## 3. Responsive behavior

- The native layout's existing breakpoint is 900 logical px. Under 900 px, only the selected column header remains in the shell and Rust sizes the selected native view to the full content area. Selecting another header switches the selected native view without rebuilding it.
- At 900 px and above, the shell lays out the four headers in equal fractions. Native view bounds continue to be computed in Rust below the 68 px shell.
- Below 520 CSS px, the product wordmark text and drag grip are hidden while the app mark, workspace control, primary actions, settings, selected title, and overflow remain usable. Icons have accessible names and tooltips; no required control should overlap or cause horizontal scroll.
- Divider visuals target 4 px. D2 must expand pointer interaction to a sufficiently large target without changing the visible divider width.

## 4. Design tokens

Tokens live in `web/style.css` as CSS custom properties. Values are intentionally small and can be tuned at review without component rewrites.

| Token family | D1 tokens / rule |
|---|---|
| Typography | `Segoe UI Variable`, `Segoe UI`, sans-serif; 12 px body/control baseline, 13 px wordmark, 11 px supporting/dialog note |
| Spacing | 4, 8, 12, 16 px rhythm (`--space-1`…`--space-4`) |
| Dimensions | workspace 36 px; column header 32 px; chrome 68 px; visual divider 4 px |
| Surfaces | canvas, bar, surface, hover, active; shared semantic variables for light/dark |
| Color | restrained blue accent; neutral text, muted text, and border; system theme follows `prefers-color-scheme` |
| Border | 1 px separators; 4 px and 6 px corner radii |
| Focus | 2 px accent outline with offset, visible for keyboard focus |
| Icons | inline SVG, 16 px standard / 14 px compact; `currentColor` stroke; no icon font |
| Interaction | visible hover, focus, active, disabled, and close-hover states; state is not conveyed through color alone |

Theme preference is stored as `light`, `dark`, or `system` in the validated local workspace JSON. A one-time legacy theme migration is implemented. No credentials, cookies, or browsing history are stored there.

## 5. Accessibility and input

- Native buttons/selects, semantic headers/navigation, explicit accessible names, active `aria-current`, and a polite live region support screen readers and keyboard use.
- Tab and Shift+Tab traverse visible controls in visual order. Enter/Space activates buttons and menu entries. While an in-shell panel is open, Tab and Shift+Tab remain within its controls, Escape closes it, and focus returns to the invoking button.
- Disabled D2 controls are skipped by ordinary tab navigation and visually muted. An accessible menu still identifies the available items.
- The selected column profile marker identifies Bluesky, Reddit, or Generic session assignment in its text alternative. Active indication combines underline/surface with an accessibility state.
- Native Windows controls remain system-provided and accessible. Shell keyboard focus rings are preserved. The native site views remain normal WebView2 documents; no script or stylesheet is injected into sites.
- This D1 keyboard review covers shell controls and in-shell panels. Cross-column site focus traversal and Escape-to-shell behavior require a defined D2 native focus contract and remain pending if not verified in the D1 runtime.

## 6. Security and architecture boundaries

- Bundled static HTML/CSS/JS stays at the privileged local shell origin.
- Tauri `workspace-shell` capability is scoped to the `shell` webview. Local commands manage validated workspace and column state, including preset defaults; no Tauri window API permissions are granted. Native remote site WebViews retain no Tauri command or window API permissions.
- Native remote site WebViews retain no Tauri commands or window API permissions. Navigation remains HTTP(S)-only and excludes the privileged shell origin; popups and website permissions remain denied by the existing native policy.
- No user-agent spoofing, scraping, API integration, post/comment/reaction functionality, remote frontend assets, backend, RSS dependency, Android work, or browser-extension infrastructure is added.

## 7. D1 verification and evidence

### Required review matrix

| Area | D1 check | Evidence status |
|---|---|---|
| Build | `cargo check`, `node --check web/app.js`, and `git diff --check` | PASS |
| Wide | Four headers, no overlap, native content begins below 68 px app chrome | PASS; controlled fixture screenshot |
| Narrow | Width below 900 px; selected header/content only | PASS after Windows Snap left. All four entries appear in the picker; switching each entry PENDING |
| Theme | Light and Dark; theme affects shell only | PASS for D1 captures. System option is implemented; changing the Windows preference while selected remains PENDING |
| Keyboard | Tab/Shift+Tab, visible focus, panel/Escape/focus return | PASS for shell activation including Enter/Space. Keyboard menu behavior remains available for review |
| DPI | Windows scaling | PASS at host-configured 150%; 100% PENDING. No system scaling setting was changed |
| Window | Native title bar and system controls visible | PASS for snap-left, minimize, maximize/restore, and normal close. Border drag across the breakpoint remains PENDING |
| Security regression | Shell-only capability scope; no remote IPC grant | PASS by static capability review; no permission changes outside the shell capability. Phase C runtime security evidence remains authoritative |

The four requested screenshots use only controlled fixture pages. They contain no authenticated feeds, personal workspace configuration, browser profile data, credentials, cookies, or tokens. They are in `docs/evidence/d1/`:

| | Wide (1200 px launch width) | Narrow (820 px launch width) |
|---|---|---|
| Light | ![Light wide shell](evidence/d1/light-wide.png) | ![Light narrow shell](evidence/d1/light-narrow.png) |
| Dark | ![Dark wide shell](evidence/d1/dark-wide.png) | ![Dark narrow shell](evidence/d1/dark-narrow.png) |

Host displays were configured at 1920×1200 and 150% scale. D1 screenshots show diagnostic render states; the current D1 snap-left runtime check confirms a narrow state. In-place border resizing, 100% OS scaling, and changing the Windows System theme preference remain pending host review.

## 8. D1 completion boundary

Included in this D1 spike: compact shell structure, token foundation, three theme choices, responsive header collapse, title/URL panels, native Windows title bar, icon/name/focus treatment, and removal of Phase C-only test controls from the visible toolbar.

## 9. D2 column controls and review evidence

- The header order is also the native-view order. Pointer reorder provides a drop-target highlight and does not recreate the child WebViews. Column identity, URL, profile badge and fixture state followed the column through two reorders.
- Native geometry remains Rust-authoritative. Dividers show a 4 px line with an 18 px hit target; adjacent columns have a 220 logical px minimum. Drag continuously changes relative widths, the workspace action equalizes all columns, and double-click equalizes its adjacent pair.
- Narrow mode and manual focus are distinct. Automatic narrow mode shows the selected column and selector; manual focus has an explicit Restore action and returns the exact previous width proportions. Full workspace persistence is D3.
- The overflow menu expands the local shell to 320 logical px because native sibling WebViews cover ordinary HTML popovers. Menu controls include rename, URL, external browser, focus/restore, duplicate, profile, and close. It keeps all privileged actions local to the shell.
- D2 runtime status: **PASS** for add, close, restore, duplicate, two reorder operations, unequal widths, equalization, focus and exact layout restore, per-column back/forward, independent scrolling, fixture capability-denial regression, and selecting all four columns from the automatic narrow-mode picker. **PENDING** for live external rendering: host DNS returned Access denied; live native border resize across the breakpoint and the D6 DPI/System-theme checks remain pending.

The following privacy-safe captures use only disposable fixture profiles:

| Unequal widths | Reordered columns | Individual focus mode |
|---|---|---|
| ![Unequal native columns](evidence/d2/unequal-columns.jpg) | ![Reordered native columns](evidence/d2/reordered-columns.jpg) | ![One column in focus mode](evidence/d2/focused-column.jpg) |

**D2 exit gate:** D2 behavior is owner-approved. D3 is accepted by the owner; successful deletion is owner-verified, while dialog interaction remains pending. D4 is the current review gate. D5 RSS/Atom remains unstarted.

## 10. D3 workspace management direction

- The existing compact workspace selector lists the configured workspaces. The adjacent workspace manager opens a local shell panel with Create, Rename, Duplicate, and Delete actions. Delete is protected by a confirmation dialog and disabled for the final remaining workspace.
- Creating a workspace seeds it with the selected column's URL, title, and profile assignment; duplication copies ordered columns and unequal relative widths while assigning fresh stable workspace/column IDs. Selection switches to the new workspace.
- Selecting a workspace loads its saved columns and closes the previous workspace's native views. The selector announces that inactive WebViews were released. Only the active workspace retains live browsing state.
- Relative unequal widths are retained independently per workspace. Theme is stored with the local configuration. Automatic narrow mode still uses the selected-column picker, independent of manual focus mode.
- D3 runtime evidence includes [a privacy-safe four-column Personal workspace screenshot](evidence/d3/workspace-personal.jpg). A separate Reading workspace image and the deletion confirmation prompt remain pending. The owner's successful deletion result is recorded in [the D3 evidence ledger](evidence/d3/TEST_EVIDENCE.md).

## 11. D4 Add Column experience

- The Add Column action opens a compact in-shell panel with three starting options: Bluesky, Reddit, and Website. Each preset supplies only a base URL, title, and default persistent profile group.
- URL and title remain editable. Bluesky lists/custom feeds, Reddit communities, and any generic website are created through ordinary user-entered URLs.
- Profile selection is explicit: Bluesky session (shared), Reddit session (shared), or Generic session. A website can intentionally reuse either platform profile.
- The panel states that content opens on the original website and that presets do not use a social API. The Rust command validates values before creating the native view.
- [Privacy-safe screenshots](evidence/d4/TEST_EVIDENCE.md) show the local fixture behind the panel. Live platform, authentication, and ordinary-site acceptance remain pending host validation.
