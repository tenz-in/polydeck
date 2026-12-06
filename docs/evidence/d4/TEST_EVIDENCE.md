# D4 primary workflows — evidence ledger

**Date:** 2026-12-06
**Build:** local Windows debug build from the D4 working tree
**Runtime profile/config:** disposable fixture-only roots outside the repository. No authenticated profile, credential, cookie, or token was inspected or changed.

## Agent-verified

| Check | Result | Evidence |
|---|---|---|
| Existing Rust regression suite | PASS | `cargo test --locked`: 12 application tests passed. The separate Phase C metrics binary has zero tests. |
| New preset defaults | PASS | Rust tests assert Bluesky → `https://bsky.app/` / `shared`, Reddit → `https://www.reddit.com/` / `isolated`, and Website → `https://example.com/` / `generic`; unsupported preset names are rejected. |
| URL/title/profile validation | PASS | Rust tests cover HTTP(S), implicit HTTPS, file URLs, embedded credentials, title bounds, and supported profile IDs. Backend validation runs before native view creation. |
| Add Column panel | PASS | Runtime opened the panel in a fixture-only workspace. Bluesky defaults were visible. Switching the preset to Reddit and Website updated URL, title, and profile fields as expected. The panel displays the editable fields and Add action without scrolling. |
| Privacy-safe add-column screenshots | PASS | [Bluesky/default panel](add-column-default.jpg) and [Website preset panel](add-column-website.jpg) show only the local controlled fixture and no personal feeds. |
| Build and static checks | PASS | `cargo build --locked`, `node --check web/app.js`, and `git diff --check` succeeded. Cargo emitted only the existing Windows incremental-cache hard-link fallback warning. |
| Normal shutdown | PASS | The fixture app was closed through its normal window close shortcut; the Polydeck window/process exited. It was launched only with the two disposable Phase C/D config/profile arguments. |
| Capability boundary review | PASS | `get_column_defaults` and `add_column` are available to the shell capability. External child WebViews remain without shell commands or Tauri command capabilities; navigation, popup, and permission guards are unchanged. |

## Owner-verified

| Check | Result | Evidence |
|---|---|---|
| Conditional D4 acceptance | OWNER-ACCEPTED — CONDITIONAL | On 2026-12-06, the owner accepted the demonstrated D4 implementation and authorized D5 technical design. Live product acceptance remains pending because the owner is unavailable for manual testing. No Product GO is claimed. |
| D3 workspace deletion | OWNER-VERIFIED PASS | On 2026-12-06, the owner reported successful workspace deletion during manual application testing. See the [D3 ledger](../d3/TEST_EVIDENCE.md). |
| Delete confirmation prompt | PENDING | Successful deletion was confirmed, but the owner did not explicitly confirm the prompt interaction. |

## Pending product acceptance

| Workflow | Result | Reason / next step |
|---|---|---|
| Bluesky main feed, list, and custom feed | PENDING | The host's prior DNS/HTTPS check was denied. Do not repeat diagnostics without new evidence. Run the documented manual host workflow in [DAILY_USE_BUILD.md](../../DAILY_USE_BUILD.md) when normal host connectivity is available. |
| Reddit personalized home and subreddit | PENDING | Same host connectivity limitation; authenticate only manually if prompted. |
| Shared authenticated sessions across columns and restart persistence | PENDING | Not exercised in D4. Existing authenticated profiles were left untouched. Confirm only by normal website UI; do not inspect browser storage. |
| Independent live-site navigation/scrolling | PENDING | D2 fixture independence is already accepted; platform-content acceptance requires live host-side rendering. |
| Ordinary website authentication and restart | PENDING | Requires a safe test account or controlled host fixture. No login was attempted. |
| Profile selection through the runtime menu | PENDING | Defaults and Rust validation passed; post-creation profile reassignment was not exercised in this D4 run. |

No website content was submitted or modified. RSS/Atom implementation, ad blocking, reading-position persistence, Android, and browser extensions remain out of scope for this D4 evidence package. D5 design is authorized; D5 implementation is not.
