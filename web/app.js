const status = document.querySelector("#status");
const uiNotice = document.querySelector("#ui-notice");
const columnBar = document.querySelector("#column-bar");
const columnTemplate = document.querySelector("#column-template");
let layout = null;
let pointerResize = null;
let pointerReorder = null;
let suppressSelectClick = false;
let resizeTimer = 0;
let resizeQueue = Promise.resolve();
let themeMigrationStarted = false;
let uiNoticeTimer = 0;
let pendingViewportRequest = null;
let viewportWorkerRunning = false;
let viewportInteractionActive = false;
let viewportReleaseRequested = false;
let reviewTraceSequence = 0;
let viewportCommandSequence = 0;
let lastPointerTraceAt = 0;

function announce(message) { status.textContent = message; }
function invoke(command, args = {}) { return window.__TAURI__.core.invoke(command, args); }
function traceReviewViewport(stage, event = null, source = "scrollbar", requestedOffset = null, errorCategory = null, commandId = null) {
  if (!layout?.reviewMode) return;
  const range = document.querySelector("#horizontal-position");
  const bounds = range.getBoundingClientRect();
  const count = layout.columns.length;
  const headerIndices = [...new Set([0, Math.floor(count / 2), Math.max(0, count - 1)])];
  const shellHeaders = headerIndices.flatMap(index => {
    const column = layout.columns[index];
    const header = column && columnBar.querySelector(`.column-header[data-id="${CSS.escape(column.id)}"]`);
    if (!header) return [];
    const rect = header.getBoundingClientRect();
    return [{ index, x: rect.left, width: rect.width }];
  });
  invoke("record_review_horizontal_trace", { record: {
    stage,
    sequence: ++reviewTraceSequence,
    commandId,
    source,
    pointerX: event && Number.isFinite(event.clientX) ? event.clientX : null,
    pointerY: event && Number.isFinite(event.clientY) ? event.clientY : null,
    trackLeft: bounds.left,
    trackWidth: bounds.width,
    rangeValue: Number(range.value),
    rangeMax: Number(range.max),
    requestedOffset: Number.isFinite(requestedOffset) ? requestedOffset : null,
    trusted: event ? event.isTrusted : null,
    errorCategory,
    shellHeaders,
  } }).catch(() => {});
}
function notifyUiFailure(message, surface) {
  announce(message);
  uiNotice.textContent = message;
  uiNotice.hidden = false;
  clearTimeout(uiNoticeTimer);
  uiNoticeTimer = setTimeout(() => { uiNotice.hidden = true; }, 6000);
  invoke("record_ui_failure", { surface }).catch(() => {});
}
async function openAppDialog(kind) {
  try { await invoke("open_app_dialog", { kind }); }
  catch (_) { notifyUiFailure("That dialog could not open. Try again.", "dialog-open"); }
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

function syncWidths() {
  if (!layout) return;
  const geometryById = new Map((layout.columnGeometry || []).map(item => [item.id, item]));
  for (const [index, column] of layout.columns.entries()) {
    const header = buttonBySelector(`.column-header[data-id="${CSS.escape(column.id)}"]`);
    const geometry = geometryById.get(column.id);
    if (header && geometry) {
      header.style.left = `${geometry.x}px`;
      header.style.width = `${geometry.width}px`;
    }
    const divider = buttonBySelector(`.column-divider[data-boundary="${index}"]`);
    if (divider) {
      divider.hidden = index >= layout.columns.length - 1;
      const edge = geometry ? geometry.x + geometry.width : 0;
      divider.style.left = `${edge}px`;
      const percent = Math.round((edge + (layout.horizontalViewport?.offset || 0)) / Math.max(1, layout.horizontalViewport?.contentWidth || 1) * 100);
      divider.setAttribute("aria-valuenow", String(percent));
      divider.setAttribute("aria-valuetext", `${percent} percent of workspace`);
    }
  }
  syncHorizontalControls();
}

function syncHorizontalControls() {
  const viewport = layout?.horizontalViewport;
  const bar = document.querySelector("#workspace-horizontal-scroll");
  const range = document.querySelector("#horizontal-position");
  const hasScrollableRange = Boolean(viewport && viewport.maxOffset > 0.5 && viewport.contentWidth > viewport.viewportWidth);
  const active = Boolean(hasScrollableRange && !layout.focusedId && viewport.viewportWidth >= 900 && layout.toolbarVisible);
  document.body.classList.toggle("has-horizontal-overflow", active);
  bar.hidden = !active;
  if (range && viewport) {
    range.max = String(Math.round(viewport.maxOffset));
    range.disabled = !active;
    if (!viewportInteractionActive) range.value = String(Math.round(viewport.offset));
    const trackWidth = Math.max(1, range.clientWidth);
    range.style.setProperty("--thumb-size", `${Math.min(trackWidth, Math.max(32, trackWidth * viewport.viewportWidth / Math.max(viewport.contentWidth, viewport.viewportWidth)))}px`);
    range.setAttribute("aria-valuetext", `${Math.round(viewport.offset)} of ${Math.round(viewport.maxOffset)} logical pixels`);
  }
  document.querySelector("#horizontal-previous").disabled = !viewport || viewport.offset <= 0.5;
  document.querySelector("#horizontal-next").disabled = !viewport || viewport.offset >= viewport.maxOffset - 0.5;
  const reviewShortcuts = document.querySelector("#review-viewport-shortcuts");
  if (reviewShortcuts) reviewShortcuts.hidden = !layout?.reviewMode || !active;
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
  if (layout.recoveryNotice) announce(layout.recoveryNotice);
  const currentId = layout.focusedId || layout.selectedId;
  document.body.classList.toggle("focus-mode", Boolean(layout.focusedId));
  document.body.classList.toggle("is-narrow", layout.horizontalViewport?.viewportWidth < 900);
  columnBar.replaceChildren();
  layout.columns.forEach((column, index) => {
    const fragment = columnTemplate.content.cloneNode(true);
    const header = fragment.querySelector(".column-header");
    header.dataset.id = column.id;
    header.dataset.kind = column.kind || "website";
    header.setAttribute("aria-label", `Column ${column.title}`);
    header.classList.toggle("is-current", column.id === currentId);
    const geometry = layout.columnGeometry?.find(item => item.id === column.id);
    if (geometry) { header.style.left = `${geometry.x}px`; header.style.width = `${geometry.width}px`; }
    const select = header.querySelector(".column-select");
    select.dataset.id = column.id;
    select.setAttribute("aria-label", `Select column ${column.title}`);
    select.setAttribute("aria-current", String(column.id === currentId));
    header.querySelector(".column-title").textContent = column.title;
    const badge = header.querySelector(".column-profile");
    badge.hidden = column.kind === "rss";
    const profileName = layout.profiles?.find(profile => profile.id === column.profileId)?.name || "Browser profile";
    badge.textContent = Array.from(profileName.trim())[0]?.toLocaleUpperCase() || "P";
    badge.classList.toggle("isolated", column.profileId !== layout.defaultProfileId);
    badge.setAttribute("aria-label", `${profileName}; profile assignment`);
    header.querySelectorAll("[data-nav]").forEach(button => {
      button.dataset.id = column.id;
      button.setAttribute("aria-label", `${button.dataset.nav} in ${column.title}`);
      button.hidden = column.kind === "rss" && button.dataset.nav !== "reload";
    });
    header.querySelector("[data-open-column-menu]").dataset.id = column.id;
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
  const restoreColumn = document.querySelector("#restore-column");
  const atLimit = Number.isFinite(layout.columnLimit) && layout.columns.length >= layout.columnLimit;
  restoreColumn.disabled = layout.closedColumns.length === 0 || atLimit;
  restoreColumn.title = atLimit ? `Column limit reached (${layout.columns.length}/${layout.columnLimit})` : "Restore recently closed column";
  const addColumn = document.querySelector("#add-column");
  addColumn.disabled = false;
  addColumn.title = atLimit
    ? `Column limit reached (${layout.columns.length}/${layout.columnLimit})`
    : `Add column (${layout.columns.length} open)`;
  addColumn.setAttribute("aria-disabled", String(atLimit));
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

document.querySelector("#settings-button").addEventListener("click", () => openAppDialog("settings"));
document.querySelector("#restore-toolbar").addEventListener("click", async () => {
  await updateLayout("set_toolbar_visibility", { visible: true }, "Workspace controls restored.");
});
document.querySelector("#workspace-manager-button").addEventListener("click", async event => {
  const bounds = event.currentTarget.getBoundingClientRect();
  try {
    await invoke("open_workspace_menu", { anchorX: bounds.left, anchorBottom: bounds.bottom });
    event.currentTarget.focus();
  } catch (_) { notifyUiFailure("The workspace menu could not open. Try again.", "workspace-menu"); }
});
document.querySelector("#workspace-select").addEventListener("click", async event => {
  const bounds = event.currentTarget.getBoundingClientRect();
  try { await invoke("open_workspace_menu", { anchorX: bounds.left, anchorBottom: bounds.bottom }); event.currentTarget.focus(); }
  catch (_) { notifyUiFailure("The workspace menu could not open. Try again.", "workspace-menu"); }
});

async function requestAddColumn() {
  if (!layout) return;
  if (Number.isFinite(layout.columnLimit) && layout.columns.length >= layout.columnLimit) {
    announce(`This workspace has reached its ${layout.columnLimit}-column limit.`);
    return;
  }
  await openAppDialog("add-column");
}
document.querySelector("#add-column").addEventListener("click", requestAddColumn);
document.querySelector("#equalize-columns").addEventListener("click", () => updateLayout("equalize_columns", {}, "Column widths equalized."));
document.querySelector("#restore-column").addEventListener("click", () => updateLayout("restore_last_column", {}, "Restored the last closed column."));
document.querySelector("#restore-focus").addEventListener("click", () => updateLayout("set_focus_mode", { id: null }, "Restored all columns."));
document.querySelector("#column-switcher").addEventListener("change", event => updateLayout("select_column", { id: event.target.value }, "Switched to selected column."));
window.__TAURI__.event.listen("shift-wheel-column", async event => {
  const direction = Number(event.payload);
  const current = layout?.columns?.findIndex(column => column.id === (layout.focusedId || layout.selectedId)) ?? -1;
  if (!Number.isInteger(direction) || ![-1, 1].includes(direction) || current < 0) return;
  const next = Math.max(0, Math.min(layout.columns.length - 1, current + direction));
  if (next !== current) await updateLayout("select_column", { id: layout.columns[next].id }, "Switched to selected column.");
});
window.__TAURI__.event.listen("column-location-changed", event => {
  const { viewLabel, url } = event.payload || {};
  if (typeof viewLabel === "string" && typeof url === "string") {
    invoke("record_column_location", { viewLabel, url }).catch(() => {});
  }
});

async function drainWorkspaceViewport() {
  if (viewportWorkerRunning) return;
  viewportWorkerRunning = true;
  try {
    while (pendingViewportRequest) {
      const request = pendingViewportRequest;
      pendingViewportRequest = null;
      traceReviewViewport("command-start", null, request.source, request.offset, null, request.commandId);
      try {
        layout = await invoke("set_horizontal_viewport", {
          offset: request.offset,
          persist: request.persist,
          commandId: request.commandId,
          source: request.source,
        });
        syncWidths();
        traceReviewViewport("command-response", null, request.source, request.offset, null, request.commandId);
      } catch (error) {
        const message = String(error).toLowerCase();
        const category = message.includes("permission") || message.includes("not allowed") ? "permission-denied"
          : message.includes("unknown command") || message.includes("not found") ? "command-registration"
          : message.includes("horizontal scrolling is unavailable") ? "command-rejected"
          : message.includes("persist") || message.includes("configuration") ? "persistence-error"
          : "invoke-error";
        traceReviewViewport("command-error", null, request.source, request.offset, category, request.commandId);
        throw error;
      }
    }
  } catch (error) {
    pendingViewportRequest = null;
    announce(`Workspace scrolling failed: ${String(error)}`);
  } finally {
    viewportWorkerRunning = false;
    if (pendingViewportRequest) {
      void drainWorkspaceViewport();
    } else if (viewportReleaseRequested) {
      viewportReleaseRequested = false;
      viewportInteractionActive = false;
      syncHorizontalControls();
    }
  }
}
function moveWorkspaceViewport(offset, persist = true, finishInteraction = false, source = "scrollbar") {
  if (!Number.isFinite(offset)) return;
  traceReviewViewport(source === "direct" ? "direct-navigation" : "input", null, source, offset);
  pendingViewportRequest = {
    offset,
    persist: Boolean(persist || pendingViewportRequest?.persist),
    source,
    commandId: ++viewportCommandSequence,
  };
  if (finishInteraction) viewportReleaseRequested = true;
  void drainWorkspaceViewport();
}
const horizontalPosition = document.querySelector("#horizontal-position");
horizontalPosition.addEventListener("pointerdown", event => { viewportInteractionActive = true; traceReviewViewport("pointerdown", event); });
horizontalPosition.addEventListener("pointermove", event => {
  const now = performance.now();
  if (event.buttons && now - lastPointerTraceAt >= 60) {
    lastPointerTraceAt = now;
    traceReviewViewport("pointermove", event);
  }
});
horizontalPosition.addEventListener("pointercancel", event => {
  traceReviewViewport("pointercancel", event);
  moveWorkspaceViewport(Number(event.currentTarget.value), true, true);
});
horizontalPosition.addEventListener("pointerup", event => {
  traceReviewViewport("pointerup", event);
  moveWorkspaceViewport(Number(event.currentTarget.value), true, true);
});
horizontalPosition.addEventListener("keydown", event => {
  if (["ArrowLeft", "ArrowRight", "PageUp", "PageDown", "Home", "End"].includes(event.key)) {
    viewportInteractionActive = true;
  }
});
horizontalPosition.addEventListener("keyup", event => {
  if (["ArrowLeft", "ArrowRight", "PageUp", "PageDown", "Home", "End"].includes(event.key)) {
    moveWorkspaceViewport(Number(event.currentTarget.value), true, true);
  }
});
horizontalPosition.addEventListener("input", event => {
  traceReviewViewport("input", event, "scrollbar", Number(event.currentTarget.value));
  moveWorkspaceViewport(Number(event.currentTarget.value), false);
});
horizontalPosition.addEventListener("change", event => {
  traceReviewViewport("change", event, "scrollbar", Number(event.currentTarget.value));
  moveWorkspaceViewport(Number(event.currentTarget.value), true, true);
});
function jumpWorkspaceViewport(where) {
  const viewport = layout?.horizontalViewport;
  if (!viewport || viewport.maxOffset <= 0) return;
  const offset = where === "first" ? 0 : where === "last" ? viewport.maxOffset : viewport.maxOffset / 2;
  moveWorkspaceViewport(offset, true, true, "direct");
}
document.querySelector("#review-first").addEventListener("click", () => jumpWorkspaceViewport("first"));
document.querySelector("#review-middle").addEventListener("click", () => jumpWorkspaceViewport("middle"));
document.querySelector("#review-last").addEventListener("click", () => jumpWorkspaceViewport("last"));
document.querySelector("#horizontal-previous").addEventListener("click", () => {
  const viewport = layout.horizontalViewport;
  moveWorkspaceViewport(Math.max(0, viewport.offset - Math.max(160, viewport.viewportWidth * .8)));
});
document.querySelector("#horizontal-next").addEventListener("click", () => {
  const viewport = layout.horizontalViewport;
  moveWorkspaceViewport(Math.min(viewport.maxOffset, viewport.offset + Math.max(160, viewport.viewportWidth * .8)));
});

async function performColumnAction(action, id, value = null) {
  if (action === "rewind") {
    await invoke("start_feed_rewind", { id, level: value })
      .then(() => announce(`Feed Rewind started (${value}).`), error => announce(`Feed Rewind could not start: ${String(error)}`));
    return;
  }
  if (action === "rewind-cancel") {
    await invoke("cancel_feed_rewind")
      .catch(error => announce(`Feed Rewind cancellation failed: ${String(error)}`));
    return;
  }
  if (action === "rename" || action === "url") {
    try { await invoke("open_edit_column_dialog", { id }); }
    catch (_) { notifyUiFailure("Edit Column could not open. Try again.", "edit-dialog-open"); }
    return;
  }
  if (action === "external") { await invoke("open_external", { id }).then(() => announce("Opened in the default browser."), error => announce(`Could not open browser: ${String(error)}`)); return; }
  if (action === "article-back") { await updateLayout("back_to_feed", { id }, "Returned to feed; the reader position is preserved."); return; }
  if (action === "feed-refresh") { await invoke("refresh_feed", { id }).then(() => announce("Feed refreshed."), error => announce(`Feed refresh failed: ${String(error)}`)); return; }
  if (action === "feed-interval") { await updateLayout("toggle_feed_refresh", { id }, "Updated feed refresh schedule."); return; }
  if (action === "duplicate") { await updateLayout("duplicate_column", { id }, "Duplicated column."); return; }
  if (action === "close") { await updateLayout("close_column", { id }, "Closed column. You can restore it from the workspace bar."); return; }
  if (action === "profile") { await updateLayout("set_profile", { id, profileId: value }, "Updated browser profile. This reloads only the selected column."); return; }
  if (action === "filter-policy") {
    const labels = { inherit: "Global network-blocking policy", enabled: "Network blocking enabled for this column", disabled: "Network blocking paused for this column" };
    await updateLayout("set_column_filter_policy", { id, policy: value }, `${labels[value] || "Network-blocking policy updated"}. The column reloads to apply it.`);
    return;
  }
  if (action === "allow-site") {
    await updateLayout("add_filter_site_exception", { id }, "Added an exact-origin site exception and reloaded this column.");
    return;
  }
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
  const menuButton = event.target.closest("button[data-open-column-menu]");
  if (menuButton) {
    const columnId = menuButton.dataset.id;
    const bounds = menuButton.getBoundingClientRect();
    try {
      await invoke("open_column_menu", { columnId, anchorX: bounds.left, anchorBottom: bounds.bottom });
      if (menuButton.isConnected) menuButton.focus();
    } catch (_) { notifyUiFailure("Column menu could not open. Try again.", "column-menu"); }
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
    const leftGeometry = layout.columnGeometry?.[boundary];
    const rightGeometry = layout.columnGeometry?.[boundary + 1];
    const offset = layout.horizontalViewport?.offset || 0;
    const pair = (leftGeometry?.width || 0) + (rightGeometry?.width || 0);
    const leftEdge = (leftGeometry?.x || 0) + offset;
    const leftShare = pair > 0 ? ((x + offset - leftEdge) / pair) : .5;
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
window.__TAURI__.event.listen("feed-rewind-escape-cancel", () => {
  invoke("cancel_feed_rewind").catch(() => {});
});
window.__TAURI__.event.listen("feed-rewind-finished", request => {
  const { outcome, level } = request.payload;
  if (outcome === "complete") announce(`Feed Rewind finished (${level}).`);
  else if (outcome === "end-of-content") announce("Reached the end of this column.");
  else if (outcome === "unsupported-root-scroll") announce("This page has no scrollable root area. Nested website scrollers are not supported.");
  else if (outcome === "cancelled") announce("Feed Rewind cancelled.");
  else if (outcome === "call-limit" || outcome === "duration-limit") announce("Feed Rewind stopped at its safety limit.");
  else if (outcome === "document-not-ready") announce("This page did not finish loading in time for Rewind.");
  else if (outcome === "callback-timeout") announce("Feed Rewind stopped safely; the page did not respond. Further runs are paused until WebView2 completes its request.");
  else if (outcome !== "shutdown") announce("Feed Rewind stopped because the page or column changed.");
});
window.__TAURI__.event.listen("native-workspace-menu-action", request => {
  const { action } = request.payload;
  if (action === "manage") openAppDialog("workspaces");
  else if (action === "add") requestAddColumn();
  else if (action === "profiles") openAppDialog("profiles");
  else if (action === "equalize") document.querySelector("#equalize-columns").click();
  else if (action === "restore") document.querySelector("#restore-column").click();
});
window.__TAURI__.event.listen("native-workspace-select-action", request => {
  invoke("select_workspace", { id: request.payload.workspaceId })
    .then(result => { render(result); announce("Switched workspace; inactive native views were released."); })
    .catch(_ => notifyUiFailure("Workspace could not be switched. Try again.", "workspace-select"));
});
window.__TAURI__.event.listen("dialog-layout-updated", request => { render(request.payload); });
window.__TAURI__.event.listen("workspace-size-changed", request => render(request.payload));
window.__TAURI__.event.listen("app-dialog-error", () => {
  notifyUiFailure("The dialog could not initialize. Close it and try again.", "dialog-initialize");
});
window.__TAURI__.event.listen("edit-column-saved", request => {
  render(request.payload);
  announce("Column saved. Website views were retained.");
});
window.__TAURI__.event.listen("edit-dialog-error", () => {
  notifyUiFailure("Edit Column could not initialize. Close it and try again.", "edit-dialog-initialize");
});
window.__TAURI__.event.listen("rss-open-article", request => {
  invoke("open_article", { request: request.payload }).then(render).catch(error => announce(`Could not open article: ${String(error)}`));
});
announce("Polydeck+ ready. Add and arrange independent website columns. Ctrl+Shift+B restores hidden controls.");
