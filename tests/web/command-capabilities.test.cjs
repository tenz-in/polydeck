const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');

const root = path.resolve(__dirname, '../..');
const read = relative => fs.readFileSync(path.join(root, relative), 'utf8');
const build = read('build.rs');
const main = read('src/main.rs');
const capabilities = Object.fromEntries(
  fs.readdirSync(path.join(root, 'capabilities'))
    .filter(file => file.endsWith('.json'))
    .map(file => {
      const capability = JSON.parse(read(`capabilities/${file}`));
      return [capability.identifier, capability];
    }),
);

const handlerBlock = main.match(/generate_handler!\[([\s\S]*?)\]\)/)?.[1] || '';
const registered = [...handlerBlock.matchAll(/\b([a-z][a-z0-9_]*)\b/g)].map(match => match[1]);
const manifest = [...build.matchAll(/^\s*"([a-z][a-z0-9_]*)",?$/gm)].map(match => match[1]);
const normalizePermission = permission => permission.slice('allow-'.length).replaceAll('-', '_');
const appPermissions = capability => capability.permissions
  .filter(permission => permission.startsWith('allow-'))
  .map(normalizePermission);
const cap = id => {
  assert.ok(capabilities[id], `Missing capability ${id}`);
  return capabilities[id];
};
const requireCommands = (id, commands) => {
  const allowed = new Set(appPermissions(cap(id)));
  for (const command of commands) assert.ok(allowed.has(command), `${id} must allow ${command}`);
};

test('registered Tauri commands have manifest entries and at least one narrow capability', () => {
  assert.equal(new Set(registered).size, registered.length, 'handler list must not contain duplicates');
  assert.deepEqual([...manifest].sort(), [...registered].sort(), 'build manifest and invoke handler must match exactly');

  const permissionOwners = new Map();
  for (const capability of Object.values(capabilities)) {
    for (const command of appPermissions(capability)) {
      assert.ok(registered.includes(command), `${capability.identifier} grants unknown command ${command}`);
      permissionOwners.set(command, [...(permissionOwners.get(command) || []), capability.identifier]);
    }
  }
  for (const command of registered) assert.ok(permissionOwners.has(command), `${command} has no generated ACL permission`);
});

test('F5.2D Reddit launcher writes the review-root protocol binding the app requires', () => {
  const launcher = read('scripts/run_f5_2d_reddit_review.ps1');
  assert.match(launcher, /mode\s*=\s*'editable-eight-column-review'/);
  assert.match(launcher, /reviewPurpose\s*=\s*\$mode/);
  for (const key of ['configuration', 'profiles', 'rssCache', 'diagnostics']) {
    assert.match(launcher, new RegExp(`${key}\\s*=`));
  }
  assert.match(launcher, /--phase-f4-review-mode/);
});

test('capabilities target only the intended local WebView and retain reviewed permission sets', () => {
  const expected = {
    'workspace-shell': {
      webviews: ['shell'],
      commands: ['shell_probe','open_column_menu','start_feed_rewind','cancel_feed_rewind','open_workspace_menu','open_edit_column_dialog','open_app_dialog','set_toolbar_visibility','set_column_filter_policy','add_filter_site_exception','get_layout','record_ui_failure','record_column_location','record_review_horizontal_trace','select_column','get_column_defaults','refresh_feed','refresh_active_feeds','open_article','back_to_feed','toggle_feed_refresh','add_column','duplicate_column','close_column','restore_last_column','move_column','resize_boundary','set_horizontal_viewport','equalize_columns','equalize_boundary','set_focus_mode','navigate_history','open_external','set_profile','set_theme','create_workspace','rename_workspace','duplicate_workspace','select_workspace','delete_workspace'],
      core: ['core:event:allow-listen'],
    },
    'edit-column-dialog': {
      webviews: ['app-dialog-edit-column'],
      commands: ['get_edit_column_dialog_data','edit_column_dialog_ready','close_edit_column_dialog','save_edit_column_dialog'],
      core: [],
    },
    'polydeck-dialog-add-column': {
      webviews: ['app-dialog-add-column'],
      commands: ['app_dialog_ready','close_app_dialog','get_app_dialog_layout','get_app_dialog_profiles','get_column_defaults','add_column'],
      core: ['core:event:allow-listen','core:event:allow-emit'],
    },
    'polydeck-dialog-workspaces': {
      webviews: ['app-dialog-workspaces'],
      commands: ['app_dialog_ready','close_app_dialog','get_app_dialog_layout','create_workspace','rename_workspace','duplicate_workspace','select_workspace','delete_workspace'],
      core: ['core:event:allow-listen','core:event:allow-emit'],
    },
    'polydeck-dialog-profiles': {
      webviews: ['app-dialog-profiles'],
      commands: ['app_dialog_ready','close_app_dialog','get_app_dialog_layout','get_app_dialog_profiles','create_app_dialog_profile','rename_app_dialog_profile'],
      core: ['core:event:allow-listen'],
    },
    'polydeck-dialog-settings': {
      webviews: ['app-dialog-settings'],
      commands: ['app_dialog_ready','close_app_dialog','get_app_dialog_layout','set_theme','set_darken_website_content','set_toolbar_visibility','set_filtering_preferences','get_filter_metrics','get_filter_list_status','update_filter_lists'],
      core: ['core:event:allow-listen','core:event:allow-emit'],
    },
  };

  assert.deepEqual(Object.keys(capabilities).sort(), Object.keys(expected).sort());
  for (const [id, permissions] of Object.entries(expected)) {
    const actual = cap(id);
    assert.deepEqual(actual.webviews, permissions.webviews, `${id} must not target remote or unrelated WebViews`);
    assert.deepEqual([...appPermissions(actual)].sort(), [...permissions.commands].sort(), `${id} command grants changed`);
    assert.deepEqual(actual.permissions.filter(permission => permission.startsWith('core:')).sort(), [...permissions.core].sort(), `${id} core grants changed`);
  }
  assert.ok(!JSON.stringify(Object.values(capabilities)).includes('*'), 'wildcard capability entries are forbidden');
});

test('frontend invocation paths are covered by their owning capability', () => {
  const checkLiteralCalls = (file, id) => {
    const source = read(file);
    const calls = [...source.matchAll(/invoke\("([a-z][a-z0-9_]*)"/g)].map(match => match[1]);
    for (const command of calls) {
      assert.ok(registered.includes(command), `${file} invokes unregistered command ${command}`);
      requireCommands(id, [command]);
    }
  };

  checkLiteralCalls('web/app.js', 'workspace-shell');
  checkLiteralCalls('web/edit-column-dialog.js', 'edit-column-dialog');

  const dialog = read('web/app-dialog.js');
  const surfaces = {
    'polydeck-dialog-add-column': ['app_dialog_ready','close_app_dialog','get_app_dialog_layout','get_app_dialog_profiles','get_column_defaults','add_column'],
    'polydeck-dialog-workspaces': ['app_dialog_ready','close_app_dialog','get_app_dialog_layout','create_workspace','rename_workspace','duplicate_workspace','select_workspace','delete_workspace'],
    'polydeck-dialog-profiles': ['app_dialog_ready','close_app_dialog','get_app_dialog_layout','get_app_dialog_profiles','create_app_dialog_profile','rename_app_dialog_profile'],
    'polydeck-dialog-settings': ['app_dialog_ready','close_app_dialog','get_app_dialog_layout','set_theme','set_toolbar_visibility','set_filtering_preferences','get_filter_metrics','get_filter_list_status','update_filter_lists'],
  };
  for (const [id, commands] of Object.entries(surfaces)) {
    for (const command of commands) {
      assert.ok(registered.includes(command), `${command} must be registered`);
      requireCommands(id, [command]);
    }
  }
  assert.match(dialog, /invoke\(command, args\)/, 'workspace operation dispatch should remain covered by the explicit operation allowlist above');
});
