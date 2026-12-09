const params = new URLSearchParams(location.search);
const kind = params.get("kind");
const content = document.querySelector("#dialog-content");
const error = document.querySelector("#form-error");
let layout = null;
let profiles = [];
let selectedProfile = null;

function invoke(command, args = {}) { return window.__TAURI__.core.invoke(command, args); }
function showError(message) { error.textContent = String(message); error.hidden = false; }
function el(tag, attrs = {}, text = "") {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(attrs)) {
    if (key === "class") node.className = value;
    else if (key === "text") node.textContent = value;
    else if (key.startsWith("on")) node.addEventListener(key.slice(2), value);
    else node.setAttribute(key, value);
  }
  if (text) node.textContent = text;
  return node;
}
function field(parent, id, label, value = "", type = "text", max = null) {
  const caption = el("label", { for: id }, label);
  const input = el("input", { id, type, autocomplete: "off" });
  if (value) input.value = value;
  if (max) input.maxLength = max;
  parent.append(caption, input);
  return input;
}
function actions(parent, onCancel, saveLabel = "Save") {
  const row = el("div", { class: "actions" });
  const cancel = el("button", { class: "button secondary", type: "button" }, "Cancel");
  const save = el("button", { class: "button primary", type: "submit" }, saveLabel);
  cancel.addEventListener("click", onCancel);
  row.append(cancel, save);
  parent.append(row);
  return save;
}
async function closeDialog() {
  try { await invoke("close_app_dialog"); }
  catch (failure) { showError(`Could not close this dialog: ${String(failure)}`); }
}
async function publishLayout(snapshot) {
  if (snapshot?.columns) {
    layout = snapshot;
    await window.__TAURI__.event.emit("dialog-layout-updated", snapshot);
  }
}
function shellForm(title, intro, eyebrow = "POLYDECK+") {
  document.querySelector("#dialog-title").textContent = title;
  document.querySelector("#dialog-intro").textContent = intro;
  document.querySelector("#dialog-eyebrow").textContent = eyebrow;
  content.replaceChildren();
  const form = el("form");
  form.addEventListener("submit", event => event.preventDefault());
  content.append(form);
  return form;
}
function setTheme(theme) {
  document.body.dataset.theme = ["light", "dark", "system"].includes(theme) ? theme : "system";
}

async function showAddColumn() {
  document.title = "Add column — Polydeck+";
  document.body.dataset.dialog = kind;
  document.querySelector("#dialog-title").textContent = "Add a column";
  document.querySelector("#dialog-intro").textContent = "A workspace organizes columns. A browser profile selects the persistent browser context shared by its columns.";
  document.querySelector("#dialog-eyebrow").textContent = "NEW COLUMN";
  const form = shellForm("Add a column", "A workspace organizes columns. A browser profile selects the persistent browser context shared by its columns.");
  const nextReviewNumber = Math.max(0, ...layout.columns.map(column => Number(/^review-column-(\d+)$/.exec(column.id)?.[1] || 0))) + 1;
  const defaults = layout.reviewMode
    ? { url: "https://tauri.localhost/site-probe.html", title: `Synthetic fixture ${nextReviewNumber}/8`, profileId: layout.defaultProfileId }
    : await invoke("get_column_defaults", { kind: "bluesky" });
  const selector = el("select", { id: "column-kind" });
  for (const [value, label] of [["bluesky", "Bluesky"], ["reddit", "Reddit"], ["website", "Website"]]) selector.append(el("option", { value }, label));
  if (!layout.reviewMode) {
    const kindLabel = el("label", { for: "column-kind" }, "Starting point");
    form.append(kindLabel, selector);
  }
  const url = field(form, "column-url", "Website URL", defaults.url, "url", 2048); url.required = true; url.spellcheck = false;
  const title = field(form, "column-title", "Column title", defaults.title, "text", 48); title.required = true;
  const profileLabel = el("label", { for: "profile-id" }, "Browser profile");
  const profile = el("select", { id: "profile-id" });
  profiles.forEach(item => profile.append(el("option", { value: item.id }, item.name)));
  profile.value = defaults.profileId;
  form.append(profileLabel, profile);
  const note = el("p", { class: "intro compact-note" }, "Original website rendering; no platform API is used."); form.append(note);
  selector.addEventListener("change", async () => {
    try {
      const preset = await invoke("get_column_defaults", { kind: selector.value });
      url.value = preset.url; title.value = preset.title; profile.value = preset.profileId;
    } catch (failure) { showError(failure); }
  });
  const save = actions(form, closeDialog, "Add column");
  form.addEventListener("submit", async event => {
    event.preventDefault(); error.hidden = true; save.disabled = true;
    try {
      const result = await invoke("add_column", { kind: "website", url: url.value.trim(), title: title.value.trim(), profileId: profile.value });
      await publishLayout(result); await closeDialog();
    } catch (failure) { showError(failure); save.disabled = false; url.focus(); }
  });
  url.focus();
}

async function showWorkspaces() {
  document.title = "Manage workspaces — Polydeck+";
  const form = shellForm("Manage workspaces", "Workspace layouts are saved locally. Deleting a workspace never removes its browser profiles or authenticated sessions.", "WORKSPACES");
  const selectLabel = el("label", { for: "workspace-id" }, "Workspace");
  const select = el("select", { id: "workspace-id" });
  layout.workspaces.forEach(item => select.append(el("option", { value: item.id }, item.name)));
  select.value = layout.activeWorkspaceId;
  form.append(selectLabel, select);
  const name = field(form, "workspace-name", "Workspace name", layout.workspaces.find(item => item.id === layout.activeWorkspaceId)?.name || "", "text", 48);
  const row = el("div", { class: "dialog-actions-grid" });
  const selectButton = el("button", { class: "button secondary", type: "button" }, "Switch");
  const create = el("button", { class: "button primary", type: "button" }, "Create");
  const rename = el("button", { class: "button secondary", type: "button" }, "Rename");
  const duplicate = el("button", { class: "button secondary", type: "button" }, "Duplicate");
  const remove = el("button", { id: "delete-workspace-trigger", class: "button danger", type: "button" }, "Delete…");
  row.append(selectButton, create, rename, duplicate, remove); form.append(row);
  const confirm = el("section", { class: "confirm-panel", role: "alertdialog", "aria-labelledby": "delete-title", hidden: "" });
  confirm.append(el("h2", { id: "delete-title" }, "Delete this workspace?"), el("p", {}, "Its local layout will be removed. Browser profiles and signed-in sessions are preserved."));
  const confirmRow = el("div", { class: "actions" });
  const keep = el("button", { class: "button secondary", type: "button" }, "Cancel");
  const deleteButton = el("button", { class: "button danger", type: "button" }, "Delete workspace");
  confirmRow.append(keep, deleteButton); confirm.append(confirmRow); form.append(confirm);
  const cancelRow = el("div", { class: "actions" });
  const close = el("button", { class: "button secondary", type: "button" }, "Close"); close.addEventListener("click", closeDialog); cancelRow.append(close); form.append(cancelRow);
  select.addEventListener("change", () => { name.value = layout.workspaces.find(item => item.id === select.value)?.name || ""; });
  const apply = async (command, args, selectNew = false) => {
    error.hidden = true;
    try {
      let result = await invoke(command, args);
      if (selectNew) {
        const added = result.workspaces.find(item => !layout.workspaces.some(old => old.id === item.id));
        if (added) result = await invoke("select_workspace", { id: added.id });
      }
      await publishLayout(result);
      return result;
    } catch (failure) { showError(failure); return null; }
  };
  selectButton.addEventListener("click", async () => { const result = await apply("select_workspace", { id: select.value }); if (result) await closeDialog(); });
  create.addEventListener("click", async () => { if (!name.value.trim()) { showError("Enter a workspace name."); name.focus(); return; } const result = await apply("create_workspace", { name: name.value.trim() }, true); if (result) await closeDialog(); });
  rename.addEventListener("click", async () => { const result = await apply("rename_workspace", { id: select.value, name: name.value.trim() }); if (result) { const item = result.workspaces.find(item => item.id === select.value); if (item) select.options[select.selectedIndex].textContent = item.name; } });
  duplicate.addEventListener("click", async () => { const result = await apply("duplicate_workspace", { id: select.value }, true); if (result) await closeDialog(); });
  remove.disabled = layout.workspaces.length <= 1;
  remove.addEventListener("click", () => { confirm.hidden = false; deleteButton.focus(); });
  keep.addEventListener("click", () => { confirm.hidden = true; remove.focus(); });
  deleteButton.addEventListener("click", async () => { const result = await apply("delete_workspace", { id: select.value }); if (result) await closeDialog(); });
  name.focus(); name.select();
}

function showSettings() {
  document.title = "Settings — Polydeck+";
  const form = shellForm("Settings", "Local appearance and workspace controls.", "PREFERENCES");
  const themeLabel = el("label", { for: "theme" }, "Theme");
  const theme = el("select", { id: "theme" });
  for (const [value, label] of [["system", "System"], ["light", "Light"], ["dark", "Dark"]]) theme.append(el("option", { value }, label));
  theme.value = layout.theme;
  const toolbar = el("label", { class: "check-row" });
  const checkbox = el("input", { type: "checkbox", id: "toolbar-visible" }); checkbox.checked = layout.toolbarVisible;
  toolbar.append(checkbox, el("span", {}, "Show workspace toolbar"));
  const darkenRow = el("label", { class: "check-row", for: "darken-website-content" });
  const darken = el("input", { type: "checkbox", id: "darken-website-content" });
  darken.checked = layout.darkenWebsiteContent !== false;
  darkenRow.append(darken, el("span", {}, "Darken website content"));
  const darkenHelp = el("p", {}, "Automatically darken websites without native dark themes when Dark mode is active.");
  form.append(themeLabel, theme, darkenRow, darkenHelp, toolbar);
  const filteringHeading = el("h2", {}, "Optional network blocking");
  const filteringHelp = el("p", {}, "EasyList blocks advertising requests and hides supported promoted elements; EasyPrivacy blocks known tracking requests. Both are off by default. Changes apply immediately. Use a column menu to pause blocking for that column if a site stops working.");
  const filtering = layout.filtering || { blockAds: false, blockTrackers: false, autoUpdateFilterLists: false, siteExceptions: [] };
  const adsRow = el("label", { class: "check-row", for: "block-ads" });
  const ads = el("input", { type: "checkbox", id: "block-ads" }); ads.checked = Boolean(filtering.blockAds);
  adsRow.append(ads, el("span", {}, "Block advertising requests"));
  const trackersRow = el("label", { class: "check-row", for: "block-trackers" });
  const trackers = el("input", { type: "checkbox", id: "block-trackers" }); trackers.checked = Boolean(filtering.blockTrackers);
  trackersRow.append(trackers, el("span", {}, "Block known tracking requests"));
  const exceptionLabel = el("label", { for: "filter-site-exceptions" }, "Allowed site origins");
  const exceptions = el("textarea", { id: "filter-site-exceptions", rows: "4", spellcheck: "false", "aria-describedby": "filter-exception-help" });
  exceptions.value = Array.isArray(filtering.siteExceptions) ? filtering.siteExceptions.join("\n") : "";
  const exceptionHelp = el("p", { id: "filter-exception-help" }, "One exact HTTP(S) origin per line (for example, https://example.com). No paths are accepted. An exception allows requests from that site when the page is reloaded.");
  const listHeading = el("h3", {}, "Filter lists");
  const listStatus = el("p", { id: "filter-list-status", role: "status" }, "Checking bundled list status…");
  const updateLists = el("button", { class: "button secondary", type: "button" }, "Update Filter Lists");
  updateLists.addEventListener("click", async () => {
    updateLists.disabled = true;
    listStatus.textContent = "Downloading and validating the official EasyList and EasyPrivacy lists…";
    try {
      const status = await invoke("update_filter_lists");
      listStatus.textContent = formatListStatus(status, "Filter lists updated successfully.");
    } catch (failure) {
      listStatus.textContent = `Update failed. The previous validated lists remain active. ${String(failure)}`;
    } finally { updateLists.disabled = false; }
  });
  function formatListStatus(status, prefix = "") {
    const updated = status.updatedUnixSeconds ? new Date(status.updatedUnixSeconds * 1000).toLocaleString() : "not updated on this device";
    const source = status.isBundledFallback ? "bundled fallback snapshots" : "official EasyList HTTPS service";
    return `${prefix ? `${prefix} ` : ""}Active source: ${source}; list version ${status.version}; last successful update ${updated}.`;
  }
  invoke("get_filter_list_status").then(status => { listStatus.textContent = formatListStatus(status); })
    .catch(() => { listStatus.textContent = "Filter-list status is unavailable; bundled snapshots remain the fallback."; });
  const autoUpdateRow = el("label", { class: "check-row", for: "auto-update-filter-lists" });
  const autoUpdate = el("input", { type: "checkbox", id: "auto-update-filter-lists" });
  autoUpdate.checked = Boolean(filtering.autoUpdateFilterLists);
  autoUpdateRow.append(autoUpdate, el("span", {}, "Automatically check for filter list updates every 24 hours while Polydeck+ is open"));
  const metricStatus = el("p", { id: "filter-session-status", role: "status" }, "Session blocking counts are local to this run and are not saved.");
  form.append(filteringHeading, filteringHelp, adsRow, trackersRow, exceptionLabel, exceptions, exceptionHelp, listHeading, listStatus, updateLists, autoUpdateRow, metricStatus);
  invoke("get_filter_metrics").then(metrics => {
    const callbackAverageUs = metrics.callbackCount ? (metrics.callbackNs / metrics.callbackCount / 1000).toFixed(1) : "0.0";
    const quantileUs = (buckets, q) => {
      const count = buckets.reduce((sum, value) => sum + value, 0);
      if (!count) return "n/a";
      const target = Math.ceil(count * q);
      let seen = 0;
      for (let index = 0; index < buckets.length; index++) {
        seen += buckets[index];
        if (seen >= target) return index === buckets.length - 1 ? "≥32768" : `≤${2 ** index}`;
      }
      return "n/a";
    };
    metricStatus.textContent = `This session: ${metrics.blockedAds} advertising and ${metrics.blockedTrackers} tracking requests blocked. Full WebView2 callback p50/p95 ${quantileUs(metrics.callbackLatencyBuckets, 0.5)}/${quantileUs(metrics.callbackLatencyBuckets, 0.95)} μs (mean ${callbackAverageUs}, max ${(metrics.callbackMaxNs / 1000).toFixed(1)} μs); matcher p50/p95 ${quantileUs(metrics.matcherLatencyBuckets, 0.5)}/${quantileUs(metrics.matcherLatencyBuckets, 0.95)} μs. Counts and timings stay on this device and reset when Polydeck+ closes.`;
  }).catch(() => { metricStatus.textContent = "Session blocking counts are currently unavailable."; });
  const save = actions(form, closeDialog, "Save settings");
  form.addEventListener("submit", async event => {
    event.preventDefault(); error.hidden = true; save.disabled = true;
    try {
      let result = await invoke("set_theme", { theme: theme.value });
      result = await invoke("set_darken_website_content", { enabled: darken.checked });
      result = await invoke("set_toolbar_visibility", { visible: checkbox.checked });
      const siteExceptions = exceptions.value.split(/\r?\n/).map(value => value.trim()).filter(Boolean);
      result = await invoke("set_filtering_preferences", { preferences: { blockAds: ads.checked, blockTrackers: trackers.checked, autoUpdateFilterLists: autoUpdate.checked, siteExceptions } });
      setTheme(theme.value); await publishLayout(result); await closeDialog();
    } catch (failure) { showError(failure); save.disabled = false; }
  });
  theme.focus();
}

async function showProfiles() {
  document.title = "Manage browser profiles — Polydeck+";
  const form = shellForm("Manage browser profiles", "Workspaces organize columns. Browser profiles select persistent browser contexts that can be shared across any website. Renaming preserves the profile identity and stored session.", "BROWSER PROFILES");
  const list = el("div", { class: "profile-list", role: "group", "aria-label": "Browser profiles" });
  const selectedName = field(form, "profile-name", "Profile name", "", "text", 40);
  const createName = field(form, "new-profile-name", "New profile name", "", "text", 40);
  const add = el("button", { class: "button primary", type: "button" }, "Create profile");
  const rename = el("button", { class: "button secondary", type: "button" }, "Rename profile");
  const rows = [];
  profiles.forEach(item => {
    const button = el("button", { type: "button", class: "profile-row", "aria-pressed": "false" });
    button.append(el("span", { class: "profile-name" }, item.name), el("span", { class: "profile-detail" }, item.id === layout.defaultProfileId ? "Default browser profile" : "Separate browser context"));
    button.addEventListener("click", () => {
      selectedProfile = item; selectedName.value = item.name;
      rows.forEach(row => row.setAttribute("aria-pressed", String(row === button)));
      selectedName.disabled = item.id === layout.defaultProfileId;
      rename.disabled = item.id === layout.defaultProfileId;
    });
    rows.push(button); list.append(button);
  });
  form.append(list);
  const row = el("div", { class: "dialog-actions-grid" }); row.append(rename, add); form.append(row);
  const closeRow = el("div", { class: "actions" }); const close = el("button", { class: "button secondary", type: "button" }, "Close"); close.addEventListener("click", closeDialog); closeRow.append(close); form.append(closeRow);
  rename.disabled = true;
  async function reloadProfiles(next, keepId = null) {
    profiles = next; selectedProfile = null; list.replaceChildren();
    const choose = (item, button) => { selectedProfile = item; selectedName.value = item.name; rows.forEach(row => row.setAttribute("aria-pressed", String(row === button))); selectedName.disabled = item.id === layout.defaultProfileId; rename.disabled = item.id === layout.defaultProfileId; };
    rows.splice(0);
    profiles.forEach(item => { const button = el("button", { type: "button", class: "profile-row", "aria-pressed": "false" }); button.append(el("span", { class: "profile-name" }, item.name), el("span", { class: "profile-detail" }, item.id === layout.defaultProfileId ? "Default browser profile" : "Separate browser context")); button.addEventListener("click", () => choose(item, button)); rows.push(button); list.append(button); if (item.id === keepId) choose(item, button); });
  }
  add.addEventListener("click", async () => { error.hidden = true; add.disabled = true; try { const next = await invoke("create_app_dialog_profile", { name: createName.value.trim() }); createName.value = ""; await reloadProfiles(next, next.at(-1)?.id); } catch (failure) { showError(failure); } finally { add.disabled = false; } });
  rename.addEventListener("click", async () => { if (!selectedProfile) return; error.hidden = true; try { const next = await invoke("rename_app_dialog_profile", { id: selectedProfile.id, name: selectedName.value.trim() }); await reloadProfiles(next, selectedProfile.id); } catch (failure) { showError(failure); } });
  if (profiles[0]) { rows[0].click(); }
  createName.focus();
}

document.addEventListener("keydown", event => {
  if (event.key !== "Escape") return;
  const confirmation = document.querySelector(".confirm-panel:not([hidden])");
  if (confirmation) {
    event.preventDefault();
    confirmation.hidden = true;
    document.querySelector("#delete-workspace-trigger")?.focus();
    return;
  }
  event.preventDefault();
  closeDialog();
});
document.querySelector("#error-close").addEventListener("click", closeDialog);

async function initialize() {
  try {
    if (!params.has("kind") || !["add-column", "workspaces", "profiles", "settings"].includes(kind)) throw new Error("The requested dialog is not available.");
    setTheme(params.get("theme"));
    layout = await invoke("get_app_dialog_layout");
    profiles = ["add-column", "profiles"].includes(kind)
      ? await invoke("get_app_dialog_profiles")
      : [];
    if (kind === "add-column") await showAddColumn();
    else if (kind === "workspaces") await showWorkspaces();
    else if (kind === "profiles") await showProfiles();
    else showSettings();
    await invoke("app_dialog_ready");
  } catch (failure) {
    content.hidden = true;
    document.querySelector("#initialization-error").hidden = false;
    await invoke("app_dialog_ready").catch(() => {});
    document.querySelector("#error-close").focus();
  }
}
initialize();
