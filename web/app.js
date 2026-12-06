const status = document.querySelector("#status");
const columnBar = document.querySelector("#column-bar");
const columnTemplate = document.querySelector("#column-template");
let layout = null;
let pointerResize = null;
let pointerReorder = null;
let suppressSelectClick = false;
let resizeTimer = 0;
let resizeQueue = Promise.resolve();
let themeMigrationStarted = false;

function announce(message) { status.textContent = message; }
function invoke(command, args = {}) { return window.__TAURI__.core.invoke(command, args); }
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
  const activeWorkspace = layout.workspaces.find(workspace => workspace.id === layout.activeWorkspaceId);
  const workspacePicker = document.querySelector("#workspace-select");
  workspacePicker.textContent = activeWorkspace?.name || "Workspace";
  workspacePicker.title = `Workspace: ${activeWorkspace?.name || "Workspace"}`;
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
    const menuTrigger = header.querySelector("[data-open-column-menu]");
    menuTrigger.id = `column-menu-trigger-${column.id}`;
    menuTrigger.dataset.id = column.id;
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
  const selectedColumn = layout.columns.find(column => column.id === (layout.focusedId || layout.selectedId));
  picker.textContent = selectedColumn?.title || "Column";
  picker.title = `Select column: ${selectedColumn?.title || "Column"}`;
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

async function openShellPopup(kind, trigger, options = {}) {
  const rect = trigger.getBoundingClientRect();
  await invoke("open_shell_popup", {
    kind,
    id: options.id ?? null,
    mode: options.mode ?? null,
    anchorX: options.alignRight ? rect.right : rect.left,
    anchorTop: rect.top,
    anchorBottom: rect.bottom,
    alignRight: Boolean(options.alignRight),
    returnFocusId: trigger.id,
  }).catch(error => announce(`Could not open menu: ${String(error)}`));
}

function restorePopupFocus(id) {
  const target = id ? document.getElementById(id) : null;
  (target?.isConnected ? target : document.querySelector("#add-column"))?.focus();
}

document.querySelector("#settings-button").addEventListener("click", async event => {
  const rect = event.currentTarget.getBoundingClientRect();
  await invoke("open_settings_popup", {
    anchorX: rect.right, anchorTop: rect.top, anchorBottom: rect.bottom,
    returnFocusId: event.currentTarget.id,
  }).catch(error => announce(`Could not open settings: ${String(error)}`));
});
document.querySelector("#restore-toolbar").addEventListener("click", async () => {
  await updateLayout("set_toolbar_visibility", { visible: true }, "Workspace controls restored.");
});
document.querySelector("#workspace-manager-button").addEventListener("click", event => openShellPopup("workspace-manager", event.currentTarget, { alignRight: true }));
document.querySelector("#workspace-select").addEventListener("click", event => openShellPopup("workspace-select", event.currentTarget));
document.querySelector("#column-switcher").addEventListener("click", event => openShellPopup("column-select", event.currentTarget));
document.querySelector("#add-column").addEventListener("click", event => openShellPopup("add-column", event.currentTarget));
document.querySelector("#equalize-columns").addEventListener("click", () => updateLayout("equalize_columns", {}, "Column widths equalized."));
document.querySelector("#restore-column").addEventListener("click", () => updateLayout("restore_last_column", {}, "Restored the last closed column."));
document.querySelector("#restore-focus").addEventListener("click", () => updateLayout("set_focus_mode", { id: null }, "Restored all columns."));

columnBar.addEventListener("click", async event => {
  const refreshButton = event.target.closest("button[data-nav=reload]");
  if (refreshButton && layout.columns.find(column => column.id === refreshButton.dataset.id)?.kind === "rss") {
    await invoke("refresh_feed", { id: refreshButton.dataset.id })
      .then(() => announce("Feed refreshed."), error => announce(`Feed refresh failed: ${String(error)}`));
    return;
  }
  const menuButton = event.target.closest("button[data-open-column-menu]");
  if (menuButton) {
    await openShellPopup("column-menu", menuButton, { id: menuButton.dataset.id, alignRight: true });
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
});

async function applyShellPopupAction(payload) {
  const { kind, action, id, value } = payload;
  if (action === "dismiss") return;
  if (kind === "column-menu" || kind === "column-edit") {
    if (action === "rename") await updateLayout("rename_column", { id, title: value }, "Column renamed.");
    else if (action === "url") await updateLayout("navigate_column", { id, url: value }, "Column URL changed.");
    else if (action === "external") await invoke("open_external", { id }).then(() => announce("Opened in the default browser."), error => announce(`Could not open browser: ${String(error)}`));
    else if (action === "duplicate") await updateLayout("duplicate_column", { id }, "Duplicated column.");
    else if (action === "close-column") await updateLayout("close_column", { id }, "Closed column. You can restore it from the workspace bar.");
    else if (action === "profile") await updateLayout("set_profile", { id, profileId: payload.profileId }, "Updated browser profile. This reloads only the selected column.");
    else if (action === "focus") {
      const next = layout.focusedId === id ? null : id;
      await updateLayout("set_focus_mode", { id: next }, next ? "Focused selected column. Other views remain open." : "Restored all columns.");
    }
  } else if (kind === "workspace-select") {
    await updateLayout("select_workspace", { id }, "Switched workspace; inactive native views were released.");
  } else if (kind === "column-select") {
    await updateLayout("select_column", { id }, "Switched to selected column.");
  } else if (kind === "workspace-manager") {
    if (action === "create") {
      const result = await updateLayout("create_workspace", { name: value }, "Created workspace.");
      const created = result?.workspaces.at(-1);
      if (created) await updateLayout("select_workspace", { id: created.id }, "Created and selected workspace.");
    } else if (action === "rename") await updateLayout("rename_workspace", { id, name: value }, "Renamed workspace.");
    else if (action === "duplicate") {
      const result = await updateLayout("duplicate_workspace", { id }, "Duplicated workspace.");
      const duplicate = result?.workspaces.at(-1);
      if (duplicate) await updateLayout("select_workspace", { id: duplicate.id }, "Duplicated and selected workspace.");
    } else if (action === "delete") await updateLayout("delete_workspace", { id }, "Deleted workspace; browser profiles were preserved.");
  } else if (kind === "add-column" && action === "add") {
    await updateLayout("add_column", {
      kind: "website", url: payload.url, title: payload.title, profileId: payload.profileId,
    }, "Added website column.");
  }
  restorePopupFocus(payload.returnFocusId);
}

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

document.addEventListener("keydown", event => {
  if (event.ctrlKey && event.shiftKey && event.key.toLowerCase() === "b" && layout && !layout.toolbarVisible) {
    event.preventDefault();
    invoke("set_toolbar_visibility", { visible: true }).then(render)
      .catch(error => announce(`Could not restore controls: ${String(error)}`));
  }
});

refresh();
window.__TAURI__.event.listen("shell-popup-action", event => {
  applyShellPopupAction(event.payload).catch(error => announce(`Menu action failed: ${String(error)}`));
});
window.__TAURI__.event.listen("shell-popup-closed", event => restorePopupFocus(event.payload));
window.__TAURI__.event.listen("shell-popup-error", event => announce(String(event.payload || "Menu could not be loaded.")));
window.__TAURI__.event.listen("options-action", async event => {
  const { action, value, returnFocusId } = event.payload;
  if (action === "theme") await invoke("set_theme", { theme: value }).then(render)
    .catch(error => announce(`Could not save theme: ${String(error)}`));
  else if (action === "hide-toolbar") await invoke("set_toolbar_visibility", { visible: false }).then(render)
    .catch(error => announce(`Could not hide controls: ${String(error)}`));
  else if (action === "show-toolbar") await invoke("set_toolbar_visibility", { visible: true }).then(render)
    .catch(error => announce(`Could not restore controls: ${String(error)}`));
  restorePopupFocus(returnFocusId);
});
window.__TAURI__.event.listen("restore-toolbar-shortcut", () => {
  if (layout && !layout.toolbarVisible) {
    invoke("set_toolbar_visibility", { visible: true }).then(render)
      .catch(error => announce(`Could not restore controls: ${String(error)}`));
  }
});
window.__TAURI__.event.listen("rss-open-article", request => {
  invoke("open_article", { request: request.payload }).then(render).catch(error => announce(`Could not open article: ${String(error)}`));
});
announce("Polydeck+ ready. Add and arrange independent website columns. Ctrl+Shift+B restores hidden controls.");
