const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const root = path.resolve(__dirname, '../..');
const html = fs.readFileSync(path.join(root, 'web/index.html'), 'utf8');
const script = fs.readFileSync(path.join(root, 'web/app.js'), 'utf8');
const dialogScript = fs.readFileSync(path.join(root, 'web/app-dialog.js'), 'utf8');
const stylesheet = fs.readFileSync(path.join(root, 'web/style.css'), 'utf8');
const dialogStylesheet = fs.readFileSync(path.join(root, 'web/app-dialog.css'), 'utf8');
const buildScript = fs.readFileSync(path.join(root, 'build.rs'), 'utf8');
const mainRs = fs.readFileSync(path.join(root, 'src/main.rs'), 'utf8');
const workspaceRs = fs.readFileSync(path.join(root, 'src/workspace.rs'), 'utf8');
const shellCapability = JSON.parse(fs.readFileSync(path.join(root, 'capabilities/shell.json'), 'utf8'));

test('shell has no expanded legacy forms, panels, or custom column menus', () => {
  for (const legacyId of [
    'workspace-panel', 'add-column-panel', 'settings-panel', 'column-form',
    'column-panel', 'workspace-name', 'fallback-theme',
  ]) assert.doesNotMatch(html, new RegExp(`id=["']${legacyId}["']`));
  assert.doesNotMatch(html, /<details[^>]*class=["'][^"']*\bcolumn-menu\b/);
  assert.doesNotMatch(html, /shell-overlay\.js/);
  assert.doesNotMatch(stylesheet, /body\.panel-open|\.panel-(?:body|footer|header)|\.menu-panel/);
});

test('workspace menu and modal paths do not activate a shell fallback', () => {
  for (const removedPath of [
    'set_shell_panel', 'openPanel(', 'closePanel(', 'workspacePanel',
    'dialogFailureRecovery', 'clearLegacyShellUi',
  ]) assert.equal(script.includes(removedPath), false, `${removedPath} must stay retired`);
  assert.match(script, /invoke\("open_workspace_menu"/);
  assert.match(script, /catch \(_\) \{ notifyUiFailure\("The workspace menu could not open\./);
  assert.match(script, /async function openAppDialog\(kind\)[\s\S]*?catch \(_\) \{ notifyUiFailure\("That dialog could not open\./);
});

test('shell script does not select retired panel controls', () => {
  for (const match of script.matchAll(/document\.querySelector\("#([^" ]+)"\)/g)) {
    const id = match[1];
    assert.match(html, new RegExp(`\\bid=["']${id}["']`), `#${id} must exist in shell markup`);
  }
});

test('native menu entry points dispatch once to their approved UI primitive', () => {
  assert.equal((script.match(/addEventListener\("click", async event => \{[\s\S]*?invoke\("open_workspace_menu"/g) || []).length, 2);
  assert.equal((script.match(/invoke\("open_app_dialog", \{ kind \}\)/g) || []).length, 1);
  assert.equal((script.match(/invoke\("open_column_menu"/g) || []).length, 1);
});

test('horizontal range keeps the dragged thumb, traces input and coalesces stale queued offsets', () => {
  assert.doesNotMatch(script, /viewportQueue\s*=\s*Promise\.resolve/);
  assert.match(script, /let pendingViewportRequest = null/);
  assert.match(script, /pendingViewportRequest = \{[\s\S]*?persist: Boolean\(persist \|\| pendingViewportRequest\?\.persist\)/);
  assert.match(script, /if \(!viewportInteractionActive\) range\.value = String\(Math\.round\(viewport\.offset\)\)/);
  assert.match(script, /invoke\("set_horizontal_viewport", \{[\s\S]*?offset: request\.offset,[\s\S]*?commandId: request\.commandId,[\s\S]*?source: request\.source,[\s\S]*?\}\)/);
  assert.match(script, /traceReviewViewport\("pointerdown", event\)/);
  assert.match(script, /traceReviewViewport\("command-error"/);
  assert.match(script, /jumpWorkspaceViewport\(where\)/);
  assert.match(html, /id="review-first"[\s\S]*?id="review-middle"[\s\S]*?id="review-last"/);
  assert.match(script, /hasScrollableRange = Boolean\(viewport && viewport\.maxOffset > 0\.5 && viewport\.contentWidth > viewport\.viewportWidth\)/);
  assert.match(script, /native-workspace-menu-action[\s\S]*?action === "add"\) requestAddColumn\(\)/);
});

test('horizontal commands are registered and permitted only for the local shell', () => {
  for (const command of ['set_horizontal_viewport', 'record_review_horizontal_trace']) {
    assert.match(buildScript, new RegExp(`"${command}"`), `${command} must generate an ACL permission`);
  }
  assert.deepEqual(shellCapability.webviews, ['shell']);
  assert.ok(shellCapability.permissions.includes('allow-set-horizontal-viewport'));
  assert.ok(shellCapability.permissions.includes('allow-record-review-horizontal-trace'));
});

test('Shift plus wheel column navigation is native and preserves ordinary wheel input', () => {
  const nativeViews = fs.readFileSync(path.join(root, 'src/native_views.rs'), 'utf8');
  assert.match(nativeViews, /message == WM_MOUSEWHEEL && \(wparam & 0xffff\) & 0x0004 != 0/);
  assert.match(nativeViews, /EnumChildWindows/);
  assert.match(nativeViews, /for child in children[\s\S]*?SetWindowSubclass\(\s*child/);
  assert.match(nativeViews, /"shift-wheel-column"/);
  assert.match(nativeViews, /Modified wheel is the explicit column-navigation gesture/);
  assert.match(nativeViews, /wheel events continue through WebView2 unchanged/);
  assert.match(script, /event\.listen\("shift-wheel-column"/);
  assert.match(script, /updateLayout\("select_column"/);
  assert.doesNotMatch(nativeViews, /addDocumentStartJavaScript|WebMessageReceived|postMessage/);
});

test('native title bars follow the saved light, dark, or system appearance', () => {
  assert.match(mainRs, /fn native_window_theme\(theme: &str\) -> Option<tauri::Theme>/);
  assert.match(mainRs, /"light" => Some\(tauri::Theme::Light\)/);
  assert.match(mainRs, /"dark" => Some\(tauri::Theme::Dark\)/);
  assert.match(mainRs, /for owned_window in app\.webview_windows\(\)\.into_values\(\)/);
  assert.match(mainRs, /\.theme\(native_theme\)/);
});

test('column addition has no artificial product limit', () => {
  assert.match(script, /layout\.columnLimit/);
  assert.match(script, /`Add column \(\$\{layout\.columns\.length\} open\)`/);
  assert.match(mainRs, /column_limit: column_limit\(state\)/);
  assert.match(workspaceRs, /pub const DEFAULT_COLUMNS_PER_VIEWPORT: usize = 8;/);
  assert.match(workspaceRs, /pub const fn column_limit\(_review_mode: bool\) -> usize\s*\{\s*usize::MAX\s*\}/);
  assert.doesNotMatch(script, /layout\.evaluationMode|fixed synthetic evaluation/);
  assert.match(dialogScript, /layout\.reviewMode[\s\S]*?https:\/\/tauri\.localhost\/site-probe\.html/);
  assert.doesNotMatch(script, /columns\.length\s*>=\s*[48]/);
});

test('Add Column keeps Website URL label adjacent to its input', () => {
  const addColumn = dialogScript.slice(dialogScript.indexOf('async function showAddColumn()'), dialogScript.indexOf('async function showWorkspaces()'));
  assert.ok(addColumn.indexOf('field(form, "column-url", "Website URL"') < addColumn.indexOf('form.append(profileLabel, profile)'));
  assert.doesNotMatch(addColumn, /insertBefore/);
});

test('profile choices remain native keyboard buttons and selection is announced', () => {
  assert.match(dialogScript, /role: "group", "aria-label": "Browser profiles"/);
  assert.match(dialogScript, /class: "profile-row", "aria-pressed": "false"/);
  assert.match(dialogStylesheet, /\.profile-row\[aria-pressed="true"\]/);
  assert.match(dialogScript, /if \(confirmation\)[\s\S]*?confirmation\.hidden = true;[\s\S]*?#delete-workspace-trigger/);
});

test('profile names and the protected default identity come from the Rust snapshot', () => {
  assert.match(script, /layout\.profiles\?\.find\(profile => profile\.id === column\.profileId\)\?\.name/);
  assert.match(script, /column\.profileId !== layout\.defaultProfileId/);
  assert.match(mainRs, /default_profile_id: profile_catalog::DEFAULT_PROFILE_ID/);
  assert.match(dialogScript, /profileId: layout\.defaultProfileId/);
  assert.match(dialogScript, /item\.id === layout\.defaultProfileId/);
  assert.doesNotMatch(script, /Bluesky session|Reddit session|Generic session/);
  assert.doesNotMatch(dialogScript, /Bluesky session|Reddit session|Generic session/);
});

test('fresh profile catalog is neutral while legacy profile aliases remain available', () => {
  const profileCatalog = fs.readFileSync(path.join(root, 'src/profile_catalog.rs'), 'utf8');
  const nativeViews = fs.readFileSync(path.join(root, 'src/native_views.rs'), 'utf8');
  assert.match(profileCatalog, /pub const DEFAULT_PROFILE_ID: &str = "generic"/);
  assert.match(profileCatalog, /name: DEFAULT_PROFILE_NAME\.into\(\)/);
  assert.match(profileCatalog, /profiles: vec!\[BrowserProfile/);
  assert.match(profileCatalog, /migrate_legacy_default_name/);
  assert.match(nativeViews, /"shared" \| "bluesky" => return Ok\(\[0x41; 16\]\)/);
  assert.match(nativeViews, /"isolated" \| "reddit" => return Ok\(\[0x42; 16\]\)/);
  assert.match(nativeViews, /crate::profile_catalog::DEFAULT_PROFILE_ID => return Ok\(\[0x43; 16\]\)/);
});
