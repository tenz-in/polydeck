const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const root = path.resolve(__dirname, '../..');
const html = fs.readFileSync(path.join(root, 'web/index.html'), 'utf8');
const script = fs.readFileSync(path.join(root, 'web/app.js'), 'utf8');
const stylesheet = fs.readFileSync(path.join(root, 'web/style.css'), 'utf8');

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
