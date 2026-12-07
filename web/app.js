const status = document.querySelector("#status");
const columnBar = document.querySelector("#column-bar");
const columnTemplate = document.querySelector("#column-template");
const columnForm = document.querySelector("#column-form");
const columnValue = document.querySelector("#column-value");
const addColumnPanel = document.querySelector("#add-column-panel");
const addColumnUrl = document.querySelector("#add-column-url");
const addColumnTitle = document.querySelector("#add-column-title");
const addColumnProfile = document.querySelector("#add-column-profile");
let layout = null;
let activePanel = null;
let panelReturnFocus = null;
let editColumnId = null;
let editMode = "rename";
let pointerResize = null;
let pointerReorder = null;
let suppressSelectClick = false;
let resizeTimer = 0;
let resizeQueue = Promise.resolve();
let themeMigrationStarted = false;
let dialogFailureRecovery = null;

function announce(message) { status.textContent = message; }
function invoke(command, args = {}) { return window.__TAURI__.core.invoke(command, args); }
async function openAppDialog(kind, recovery = null) {
  dialogFailureRecovery = recovery;
  try { await clearLegacyShellUi(); }
  catch (error) { dialogFailureRecovery = null; announce(`Could not clear the expanded shell panel: ${String(error)}`); return; }
  try { await invoke("open_app_dialog", { kind }); }
  catch (error) { dialogFailureRecovery = null; if (recovery) await recovery(error); else announce(`Could not open ${kind}: ${String(error)}`); }
}
function selectedColumn() { return layout?.columns.find(column => column.id === layout.selectedId); }
function buttonBySelector(selector) { return columnBar.querySelector(selector); }

function setTheme(theme) {
  const value = ["light", "dark", "system"].includes(theme) ? theme : "system";
  document.body.dataset.theme = value;
}

function migrateLegacyTheme(snapshot) {
  if (!snapshot.themeMigrationPending || themeMigrationStarted) return;
  themeMigrationStarted = true;
  const legacy = localStorage.getItem("polydeck-shell-theme");
  localStorage.removeItem("polydeck-shell-theme");
  const theme = ["light", "dark", "system"].includes(legacy) ? legacy : snapshot.theme;
  invoke("set_theme", { theme }).then(render).catch(error => announce("Could not migrate the saved theme: " + String(error)));
}

setTheme("system");
const columnPanel = document.querySelector("#column-form");

async function loadColumnDefaults() {
  try {
    const kind = document.querySelector("#column-kind").value;
    const defaults = await invoke("get_column_defaults", { kind });
    addColumnUrl.value = defaults.url;
    addColumnTitle.value = defaults.title;
    addColumnProfile.value = defaults.profileId;
    document.querySelector("#add-column-profile-controls").hidden = kind === "rss";
    addColumnUrl.type = "text";
    addColumnUrl.placeholder = kind === "rss" ? "https://example.com/feed.xml" : "https://example.com";
    document.querySelector("#add-column-note").textContent = kind === "rss"
      ? "HTTPS RSS 2.0 or Atom feeds only. HTML summaries and images are omitted."
      : "Presets open original websites in native WebViews; no social API is used.";
  } catch (error) {
    document.querySelector("#add-column-note").textContent = `Could not load this starting option: ${String(error)}`;
  }
}

async function openPanel(panel, focusTarget) {
  if (activePanel) await closePanel();
  panelReturnFocus = document.activeElement;
  try {
    await invoke("set_shell_panel", { open: true });
    document.body.classList.add("panel-open");
    panel.hidden = false;
    activePanel = panel;
    focusTarget?.focus();
  } catch (error) { announce(`Could not open panel: ${String(error)}`); }
}

async function closePanel() {
  if (!activePanel) return;
  activePanel.hidden = true;
  activePanel = null;
  document.body.classList.remove("panel-open");
  try { await invoke("set_shell_panel", { open: false }); }
  catch (error) { announce(`Could not restore content area: ${String(error)}`); }
  if (panelReturnFocus?.isConnected) panelReturnFocus.focus();
  panelReturnFocus = null;
}

async function clearLegacyShellUi() {
  const previousFocus = panelReturnFocus;
  const cleared = await window.PolydeckShellOverlay.clearBeforeNativeUi({
    panels: [...document.querySelectorAll(".panel")],
    menus: [...columnBar.querySelectorAll(".column-menu")],
    body: document.body,
    force: Boolean(activePanel || panelReturnFocus),
    resetNative: () => invoke("set_shell_panel", { open: false }),
  });
  if (cleared) {
    activePanel = null;
    panelReturnFocus = null;
    if (previousFocus?.isConnected) previousFocus.focus();
  }
  return cleared;
}

function syncWidths() {
  if (!layout) return;
  let left = 0;
  for (const [index, column] of layout.columns.entries()) {
    const header = buttonBySelector(`.column-header[data-id="${CSS.escape(column.id)}"]`);
    if (header) header.style.flexBasis = `${column.width * 100}%`;
    left += column.width;
    const divider = buttonBySelector(`.column-divider[data-boundary="${index}"]`);
    if (divider) {
      divider.hidden = index >= layout.columns.length - 1;
      divider.style.left = `${left * 100}%`;
      divider.setAttribute("aria-valuenow", String(Math.round(left * 100)));
      divider.setAttribute("aria-valuetext", `${Math.round(left * 100)} percent of workspace`);
    }
  }
}

function render(nextLayout) {
  layout = nextLayout;
  if (!layout) return;
  migrateLegacyTheme(layout);
  setTheme(layout.theme);
  document.body.classList.toggle("toolbar-hidden", !layout.toolbarVisible);
  document.querySelector("#restore-toolbar").hidden = layout.toolbarVisible;
  const workspacePicker = document.querySelector("#workspace-select");
  const activeWorkspace = layout.workspaces.find(workspace => workspace.id === layout.activeWorkspaceId);
  workspacePicker.textContent = activeWorkspace?.name || "Workspace";
  workspacePicker.title = `Choose workspace · ${workspacePicker.textContent}`;
  workspacePicker.setAttribute("aria-label", `Choose workspace, current: ${workspacePicker.textContent}`);
  document.querySelector("#workspace-delete").disabled = layout.workspaces.length <= 1;
  if (layout.recoveryNotice) announce(layout.recoveryNotice);
  const currentId = layout.focusedId || layout.selectedId;
  document.body.classList.toggle("focus-mode", Boolean(layout.focusedId));
  columnBar.replaceChildren();
  layout.columns.forEach((column, index) => {
    const fragment = columnTemplate.content.cloneNode(true);
    const header = fragment.querySelector(".column-header");
    header.dataset.id = column.id;
    header.dataset.kind = column.kind || "website";
    header.setAttribute("aria-label", `Column ${column.title}`);
    header.classList.toggle("is-current", column.id === currentId);
    header.style.flexBasis = `${column.width * 100}%`;
    const select = header.querySelector(".column-select");
    select.dataset.id = column.id;
    select.setAttribute("aria-label", `Select column ${column.title}`);
    select.setAttribute("aria-current", String(column.id === currentId));
    header.querySelector(".column-title").textContent = column.title;
    const redditWidthHint = header.querySelector(".reddit-width-hint");
    let host = "";
    try { host = new URL(column.url).hostname.toLowerCase(); } catch {}
    const isReddit = host === "reddit.com" || host.endsWith(".reddit.com");
    const shellWidth = columnBar.clientWidth;
    const effectiveWidth = (layout.focusedId === column.id || shellWidth < 900)
      ? shellWidth : shellWidth * column.width;
    redditWidthHint.hidden = !isReddit || effectiveWidth >= 520;
    const badge = header.querySelector(".column-profile");
    badge.hidden = column.kind === "rss";
    badge.textContent = column.profileId === "shared" ? "S" : column.profileId === "generic" ? "G" : "I";
    badge.classList.toggle("isolated", column.profileId === "isolated");
    const profileName = { shared: "Bluesky session", isolated: "Reddit session", generic: "Generic session" }[column.profileId] || "Browser session";
    badge.setAttribute("aria-label", `${profileName}; profile assignment`);
    header.querySelectorAll("[data-nav]").forEach(button => {
      button.dataset.id = column.id;
      button.setAttribute("aria-label", `${button.dataset.nav} in ${column.title}`);
      button.hidden = column.kind === "rss" && button.dataset.nav !== "reload";
    });
    header.querySelectorAll("[data-action]").forEach(button => { button.dataset.id = column.id; });
    const focusAction = header.querySelector('[data-action="focus"]');
    if (layout.focusedId === column.id) focusAction.textContent = "Restore all columns";
    const closeAction = header.querySelector('[data-action="close"]');
    closeAction.disabled = layout.columns.length <= 1;
    closeAction.title = closeAction.disabled ? "At least one column must remain open" : "Close column";
    const duplicateAction = header.querySelector('[data-action="duplicate"]');
    duplicateAction.disabled = layout.columns.length >= 4;
    duplicateAction.title = duplicateAction.disabled ? "The PoC supports at most four columns" : "Duplicate column";
    header.querySelector('[data-action="article-back"]').hidden = !column.articleActive;
    header.querySelector('[data-action="feed-refresh"]').hidden = true;
    const refreshToggle = header.querySelector('[data-action="feed-interval"]');
    refreshToggle.hidden = true;
    refreshToggle.textContent = column.refreshMinutes == null ? "Turn automatic refresh on (30 min)" : "Turn automatic refresh off";
    header.querySelector(".profile-submenu").hidden = column.kind === "rss";
    columnBar.append(header);
    if (index < layout.columns.length - 1) {
      const divider = fragment.querySelector(".column-divider");
      divider.dataset.boundary = String(index);
      divider.setAttribute("aria-valuemin", "0");
      divider.setAttribute("aria-valuemax", "100");
      divider.setAttribute("aria-valuenow", String(Math.round((layout.columns.slice(0, index + 1).reduce((sum, item) => sum + item.width, 0)) * 100)));
      columnBar.append(divider);
    }
  });
  const picker = document.querySelector("#column-switcher");
  const priorPicker = picker.value;
  picker.replaceChildren(...layout.columns.map(column => {
    const option = document.createElement("option");
    option.value = column.id;
    option.textContent = column.title;
    return option;
  }));
  picker.value = layout.focusedId || layout.selectedId || priorPicker;
  document.querySelector("#restore-column").disabled = layout.closedColumns.length === 0 || layout.columns.length >= 4;
  document.querySelector("#add-column").disabled = layout.columns.length >= 4;
  const restoreFocus = document.querySelector("#restore-focus");
  restoreFocus.hidden = !layout.focusedId;
  syncWidths();
}

async function refresh() {
  try { render(await invoke("get_layout")); }
  catch (error) { announce(`Could not read column layout: ${String(error)}`); }
}

async function updateLayout(command, args = {}, message = "Column layout updated.") {
  try {
    const result = await invoke(command, args);
    if (result?.columns) render(result);
    if (message) announce(message);
    return result;
  } catch (error) {
    announce(`Action failed: ${String(error)}`);
    return null;
  }
}

document.querySelector("#settings-button").addEventListener("click", async event => {
  await openAppDialog("settings", async error => {
      announce(`Settings dialog unavailable; using the shell fallback: ${String(error)}`);
      document.querySelector("#fallback-theme").value = layout?.theme || "system";
      document.querySelector("#fallback-toolbar").checked = Boolean(layout?.toolbarVisible);
      await openPanel(document.querySelector("#settings-panel"), document.querySelector("#fallback-theme"));
    });
});
document.querySelector("#settings-panel").addEventListener("submit", async event => {
  event.preventDefault();
  const theme = document.querySelector("#fallback-theme").value;
  let result = await updateLayout("set_theme", { theme }, "Saved appearance settings.");
  if (result) result = await updateLayout("set_toolbar_visibility", { visible: document.querySelector("#fallback-toolbar").checked }, null);
  if (result) await closePanel();
});
document.querySelector("#restore-toolbar").addEventListener("click", async () => {
  await updateLayout("set_toolbar_visibility", { visible: true }, "Workspace controls restored.");
});
const workspacePanel = document.querySelector("#workspace-panel");
document.querySelector("#workspace-manager-button").addEventListener("click", async event => {
  const bounds = event.currentTarget.getBoundingClientRect();
  try { await clearLegacyShellUi(); }
  catch (error) { announce(`Could not close the expanded shell panel: ${String(error)}`); return; }
  try {
    await invoke("open_workspace_menu", { anchorX: bounds.left, anchorBottom: bounds.bottom });
    event.currentTarget.focus();
  } catch (error) {
    announce(`Native workspace menu unavailable; using the expanded manager: ${String(error)}`);
    await openPanel(workspacePanel, document.querySelector("#workspace-name"));
  }
});
document.querySelector("#workspace-select").addEventListener("click", async event => {
  const bounds = event.currentTarget.getBoundingClientRect();
  try { await clearLegacyShellUi(); }
  catch (error) { announce(`Could not close the expanded shell panel: ${String(error)}`); return; }
  try { await invoke("open_workspace_menu", { anchorX: bounds.left, anchorBottom: bounds.bottom }); }
  catch (error) { announce(`Workspace menu unavailable: ${String(error)}`); await openPanel(workspacePanel, document.querySelector("#workspace-name")); }
});
document.querySelector("#workspace-create").addEventListener("click", async () => {
  const name = document.querySelector("#workspace-name").value.trim();
  const result = await updateLayout("create_workspace", { name }, "Created workspace.");
  if (result) {
    const id = result.workspaces.at(-1).id;
    await updateLayout("select_workspace", { id }, "Created and selected workspace.");
    document.querySelector("#workspace-name").value = "";
  }
});
document.querySelector("#workspace-rename").addEventListener("click", async () => {
  const name = document.querySelector("#workspace-name").value.trim();
  const result = await updateLayout("rename_workspace", { id: layout.activeWorkspaceId, name }, "Renamed workspace.");
  if (result) document.querySelector("#workspace-name").value = "";
});
document.querySelector("#workspace-duplicate").addEventListener("click", async () => {
  const result = await updateLayout("duplicate_workspace", { id: layout.activeWorkspaceId }, "Duplicated workspace.");
  if (result) await updateLayout("select_workspace", { id: result.workspaces.at(-1).id }, "Duplicated and selected workspace.");
});
document.querySelector("#workspace-delete").addEventListener("click", async () => {
  const active = layout.workspaces.find(item => item.id === layout.activeWorkspaceId);
  if (!active || layout.workspaces.length <= 1) return;
  if (!window.confirm("Delete workspace “" + active.name + "”? Its browser profiles and authenticated sessions will remain available.")) return;
  await updateLayout("delete_workspace", { id: active.id }, "Deleted workspace; browser profiles were preserved.");
});
document.querySelector("#workspace-name").addEventListener("keydown", event => { if (event.key === "Enter") { event.preventDefault(); document.querySelector("#workspace-rename").click(); } });
document.querySelectorAll("[data-close-panel]").forEach(button => button.addEventListener("click", closePanel));

function openColumnPanel(mode, id) {
  editMode = mode;
  editColumnId = id;
  const column = layout.columns.find(item => item.id === id);
  const isUrl = mode === "url";
  document.querySelector("#column-panel-title").textContent = isUrl ? "Change column URL" : "Rename column";
  document.querySelector("#column-value-label").textContent = isUrl ? "Website URL" : "Column title";
  columnValue.type = isUrl ? "url" : "text";
  columnValue.placeholder = isUrl ? "https://example.com" : "Column title";
  columnValue.value = isUrl ? column.url : column.title;
  document.querySelector("#column-panel-note").textContent = "Changes apply only to this column.";
  openPanel(columnPanel, columnValue);
}

columnForm.addEventListener("submit", async event => {
  event.preventDefault();
  const value = columnValue.value.trim();
  if (!value || !editColumnId) return;
  const column = layout.columns.find(item => item.id === editColumnId);
  if (editMode === "rename") {
    const result = await updateLayout("rename_column", { id: editColumnId, title: value }, `Renamed ${column?.title || "column"}.`);
    if (result) await closePanel();
    return;
  }
  const result = await updateLayout("navigate_column", { id: editColumnId, url: value }, `Navigating ${column?.title || "column"}.`);
  if (result) {
    if (column?.kind === "rss") invoke("refresh_feed", { id: column.id }).catch(error => announce(`Feed refresh failed: ${String(error)}`));
    await closePanel();
  }
  else { document.querySelector("#column-panel-note").textContent = "That URL could not be opened. Use an external HTTP or HTTPS address."; columnValue.focus(); }
});

document.querySelector("#add-column").addEventListener("click", async () => {
  await openAppDialog("add-column", async error => { announce(`Add Column dialog unavailable; using the shell form: ${String(error)}`); await loadColumnDefaults(); await openPanel(addColumnPanel, addColumnUrl); });
});
document.querySelector("#column-kind").addEventListener("change", loadColumnDefaults);
addColumnPanel.addEventListener("submit", async event => {
  event.preventDefault();
  if (!layout || layout.columns.length >= 4) return;
  const kind = document.querySelector("#column-kind").value;
  const result = await updateLayout("add_column", {
    kind: kind === "rss" ? "rss" : "website",
    url: addColumnUrl.value.trim(),
    title: addColumnTitle.value.trim(),
    profileId: kind === "rss" ? "generic" : addColumnProfile.value,
  }, kind === "rss" ? "Added RSS/Atom column." : "Added website column.");
  if (result) await closePanel();
  else addColumnUrl.focus();
});
document.querySelector("#equalize-columns").addEventListener("click", () => updateLayout("equalize_columns", {}, "Column widths equalized."));
document.querySelector("#restore-column").addEventListener("click", () => updateLayout("restore_last_column", {}, "Restored the last closed column."));
document.querySelector("#restore-focus").addEventListener("click", () => updateLayout("set_focus_mode", { id: null }, "Restored all columns."));
document.querySelector("#column-switcher").addEventListener("change", event => updateLayout("select_column", { id: event.target.value }, "Switched to selected column."));

async function closeColumnMenus(except = null) {
  const menus = [...columnBar.querySelectorAll(".column-menu[open]")].filter(menu => menu !== except);
  if (!menus.length) return;
  menus.forEach(menu => { menu.open = false; });
  document.body.classList.remove("panel-open");
  await invoke("set_shell_panel", { open: false }).catch(error => announce(`Could not close column menu: ${String(error)}`));
}

async function performColumnAction(action, id, value = null) {
  await closeColumnMenus();
  if (action === "rename" || action === "url") {
    editMode = action;
    editColumnId = id;
    try { await clearLegacyShellUi(); }
    catch (error) { announce(`Could not close the expanded shell panel: ${String(error)}`); return; }
    try { await invoke("open_edit_column_dialog", { id }); }
    catch (error) {
      announce(`Edit dialog unavailable; using the expanded form: ${String(error)}`);
      openColumnPanel(action, id);
    }
    return;
  }
  if (action === "external") { await invoke("open_external", { id }).then(() => announce("Opened in the default browser."), error => announce(`Could not open browser: ${String(error)}`)); return; }
  if (action === "article-back") { await updateLayout("back_to_feed", { id }, "Returned to feed; the reader position is preserved."); return; }
  if (action === "feed-refresh") { await invoke("refresh_feed", { id }).then(() => announce("Feed refreshed."), error => announce(`Feed refresh failed: ${String(error)}`)); return; }
  if (action === "feed-interval") { await updateLayout("toggle_feed_refresh", { id }, "Updated feed refresh schedule."); return; }
  if (action === "duplicate") { await updateLayout("duplicate_column", { id }, "Duplicated column."); return; }
  if (action === "close") { await updateLayout("close_column", { id }, "Closed column. You can restore it from the workspace bar."); return; }
  if (action === "profile") { await updateLayout("set_profile", { id, profileId: value }, "Updated browser profile. This reloads only the selected column."); return; }
  if (action === "focus") {
    const next = layout.focusedId === id ? null : id;
    await updateLayout("set_focus_mode", { id: next }, next ? "Focused selected column. Other views remain open." : "Restored all columns.");
  }
}

columnBar.addEventListener("click", async event => {
  const refreshButton = event.target.closest("button[data-nav=reload]");
  if (refreshButton && layout.columns.find(column => column.id === refreshButton.dataset.id)?.kind === "rss") {
    await invoke("refresh_feed", { id: refreshButton.dataset.id })
      .then(() => announce("Feed refreshed."), error => announce(`Feed refresh failed: ${String(error)}`));
    return;
  }
  const menuSummary = event.target.closest(".column-menu > summary");
  if (menuSummary) {
    event.preventDefault();
    const menu = menuSummary.parentElement;
    if (menu.open) {
      await closeColumnMenus();
      return;
    }
    await closeColumnMenus();
    try { await clearLegacyShellUi(); }
    catch (error) { announce(`Could not close the expanded shell panel: ${String(error)}`); return; }
    const columnId = menu.closest(".column-header")?.dataset.id;
    const bounds = menuSummary.getBoundingClientRect();
    try {
      await invoke("open_column_menu", { columnId, anchorX: bounds.left, anchorBottom: bounds.bottom });
      if (menuSummary.isConnected) menuSummary.focus();
    } catch (error) {
      announce(`Native column menu unavailable; using the expanded menu: ${String(error)}`);
      try {
        await invoke("set_shell_panel", { open: true });
        document.body.classList.add("panel-open");
        menu.open = true;
      } catch (fallbackError) { announce(`Could not open column menu: ${String(fallbackError)}`); }
    }
    return;
  }
  const navButton = event.target.closest("button[data-nav]");
  if (navButton) {
    await invoke("navigate_history", { id: navButton.dataset.id, action: navButton.dataset.nav })
      .catch(error => announce(`Navigation failed: ${String(error)}`));
    return;
  }
  const selectButton = event.target.closest("button.column-select");
  if (selectButton) {
    if (suppressSelectClick) { suppressSelectClick = false; return; }
    const result = await updateLayout("select_column", { id: selectButton.dataset.id }, "Selected column.");
    if (result) columnBar.querySelector(`.column-select[data-id="${CSS.escape(result.selectedId)}"]`)?.focus();
    return;
  }
  const actionButton = event.target.closest("button[data-action]");
  if (!actionButton || actionButton.disabled) return;
  await performColumnAction(actionButton.dataset.action, actionButton.dataset.id, actionButton.dataset.profile ?? null);
});

columnBar.addEventListener("pointerdown", event => {
  const select = event.target.closest(".column-select");
  if (!select || event.button !== 0) return;
  pointerReorder = { id: select.dataset.id, x: event.clientX, y: event.clientY, started: false };
});

columnBar.addEventListener("pointermove", event => {
  if (!pointerReorder) return;
  if (!pointerReorder.started && Math.hypot(event.clientX - pointerReorder.x, event.clientY - pointerReorder.y) < 7) return;
  pointerReorder.started = true;
  const header = event.target.closest(".column-header");
  columnBar.querySelectorAll(".is-drop-target").forEach(item => item.classList.remove("is-drop-target"));
  if (header && header.dataset.id !== pointerReorder.id) header.classList.add("is-drop-target");
});

columnBar.addEventListener("pointerup", async event => {
  if (!pointerReorder) return;
  const reorder = pointerReorder;
  pointerReorder = null;
  columnBar.querySelectorAll(".is-drop-target").forEach(item => item.classList.remove("is-drop-target"));
  if (!reorder.started) return;
  suppressSelectClick = true;
  setTimeout(() => { suppressSelectClick = false; }, 0);
  const header = event.target.closest(".column-header");
  if (!header || header.dataset.id === reorder.id) return;
  const targetIndex = layout.columns.findIndex(column => column.id === header.dataset.id);
  await updateLayout("move_column", { id: reorder.id, targetIndex }, "Reordered columns; live WebViews retained.");
});
columnBar.addEventListener("pointercancel", () => {
  pointerReorder = null;
  columnBar.querySelectorAll(".is-drop-target").forEach(item => item.classList.remove("is-drop-target"));
});

function queueResize(boundary, x, width, persist = false) {
  clearTimeout(resizeTimer);
  resizeTimer = setTimeout(() => {
    const prefix = layout.columns.slice(0, boundary).reduce((sum, column) => sum + column.width, 0);
    const pair = layout.columns[boundary].width + layout.columns[boundary + 1].width;
    const leftShare = ((x / width) - prefix) / pair;
    resizeQueue = resizeQueue.then(async () => {
      const next = await invoke("resize_boundary", { boundary, leftShare, persist });
      // Keep the divider DOM node alive while it owns pointer capture. Replacing
      // the column bar during a drag cancels capture after the first update.
      layout = next;
      syncWidths();
    }).catch(error => announce(`Resize failed: ${String(error)}`));
  }, 30);
}

columnBar.addEventListener("pointerdown", event => {
  const divider = event.target.closest(".column-divider");
  if (!divider || layout.focusedId || document.body.classList.contains("is-narrow")) return;
  const rect = columnBar.getBoundingClientRect();
  pointerResize = { boundary: Number(divider.dataset.boundary), width: rect.width, pointerId: event.pointerId };
  divider.classList.add("is-dragging");
  divider.setPointerCapture(event.pointerId);
  event.preventDefault();
});
columnBar.addEventListener("pointermove", event => {
  if (!pointerResize || event.pointerId !== pointerResize.pointerId) return;
  const rect = columnBar.getBoundingClientRect();
  queueResize(pointerResize.boundary, event.clientX - rect.left, rect.width, false);
});
function endResize(event) {
  if (!pointerResize || event.pointerId !== pointerResize.pointerId) return;
  const rect = columnBar.getBoundingClientRect();
  const boundary = pointerResize.boundary;
  columnBar.querySelector(`.column-divider[data-boundary="${boundary}"]`)?.classList.remove("is-dragging");
  queueResize(boundary, event.clientX - rect.left, rect.width, true);
  pointerResize = null;
}
columnBar.addEventListener("pointerup", endResize);
columnBar.addEventListener("pointercancel", endResize);
columnBar.addEventListener("dblclick", event => {
  const divider = event.target.closest(".column-divider");
  if (divider) updateLayout("equalize_boundary", { boundary: Number(divider.dataset.boundary) }, "Adjacent column widths equalized.");
});
columnBar.addEventListener("keydown", event => {
  const divider = event.target.closest(".column-divider");
  if (!divider || !["ArrowLeft", "ArrowRight"].includes(event.key)) return;
  event.preventDefault();
  const boundary = Number(divider.dataset.boundary);
  const left = layout.columns[boundary].width;
  const pair = left + layout.columns[boundary + 1].width;
  const adjustment = event.key === "ArrowLeft" ? -.025 : .025;
  updateLayout("resize_boundary", { boundary, leftShare: left / pair + adjustment }, "Adjusted adjacent column widths.");
});

const narrowObserver = new ResizeObserver(([entry]) => {
  document.body.classList.toggle("is-narrow", entry.contentRect.width < 900);
});
narrowObserver.observe(document.documentElement);

document.addEventListener("click", event => {
  if (!event.target.closest(".column-menu")) closeColumnMenus();
});
document.addEventListener("keydown", event => {
  if (event.ctrlKey && event.shiftKey && event.key.toLowerCase() === "b" && layout && !layout.toolbarVisible) {
    event.preventDefault();
    invoke("set_toolbar_visibility", { visible: true }).then(render)
      .catch(error => announce(`Could not restore controls: ${String(error)}`));
  }
  if (!activePanel) return;
  if (event.key === "Escape") { event.preventDefault(); closePanel(); return; }
  if (event.key === "Tab") {
    const items = [...activePanel.querySelectorAll("button:not(:disabled), input:not(:disabled)")];
    const first = items[0]; const last = items.at(-1);
    if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last?.focus(); }
    else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first?.focus(); }
  }
});

refresh();
window.__TAURI__.event.listen("restore-toolbar-shortcut", () => {
  if (layout && !layout.toolbarVisible) {
    invoke("set_toolbar_visibility", { visible: true }).then(render)
      .catch(error => announce(`Could not restore controls: ${String(error)}`));
  }
});
window.__TAURI__.event.listen("native-column-menu-action", request => {
  const { columnId, action, value } = request.payload;
  performColumnAction(action, columnId, value ?? null);
});
window.__TAURI__.event.listen("native-workspace-menu-action", request => {
  const { action } = request.payload;
  if (action === "manage") openAppDialog("workspaces", async error => { announce(`Workspace dialog unavailable; using the shell form: ${String(error)}`); await openPanel(workspacePanel, document.querySelector("#workspace-name")); });
  else if (action === "add") document.querySelector("#add-column").click();
  else if (action === "profiles") openAppDialog("profiles", error => announce(`Profile manager is unavailable; existing profiles remain selectable from a column menu: ${String(error)}`));
  else if (action === "equalize") document.querySelector("#equalize-columns").click();
  else if (action === "restore") document.querySelector("#restore-column").click();
});
window.__TAURI__.event.listen("native-workspace-select-action", request => {
  updateLayout("select_workspace", { id: request.payload.workspaceId }, "Switched workspace; inactive native views were released.");
});
window.__TAURI__.event.listen("dialog-layout-updated", request => { render(request.payload); });
window.__TAURI__.event.listen("app-dialog-error", async request => {
  announce(request.payload);
  const recovery = dialogFailureRecovery; dialogFailureRecovery = null;
  if (recovery) await recovery(request.payload);
});
window.__TAURI__.event.listen("edit-column-saved", request => {
  render(request.payload);
  announce("Column saved. Website views were retained.");
});
window.__TAURI__.event.listen("edit-dialog-error", request => {
  announce(request.payload);
  if (editColumnId) openColumnPanel(editMode, editColumnId);
});
window.__TAURI__.event.listen("rss-open-article", request => {
  invoke("open_article", { request: request.payload }).then(render).catch(error => announce(`Could not open article: ${String(error)}`));
});
announce("Polydeck+ ready. Add and arrange independent website columns. Ctrl+Shift+B restores hidden controls.");
