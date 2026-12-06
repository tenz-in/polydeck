(() => {
  "use strict";
  const data = window.__POLYDECK_POPUP_DATA__ || {};
  const content = document.querySelector("#menu-content");
  const title = document.querySelector("#popup-title");
  const fallback = document.querySelector("#popup-fallback");
  window.__POLYDECK_POPUP_READY__ = false;

  function route(action, fields = {}) {
    const query = new URLSearchParams({ kind: data.kind, action });
    for (const [key, value] of Object.entries(fields)) if (value != null) query.set(key, String(value));
    location.href = `https://tauri.localhost/shell-popup-action?${query}`;
  }
  function button(label, action, fields = {}, className = "") {
    const control = document.createElement("button");
    control.type = "button";
    control.className = className;
    control.textContent = label;
    control.addEventListener("click", () => route(action, fields));
    return control;
  }
  function localButton(label, className = "") {
    const control = document.createElement("button");
    control.type = "button";
    control.className = className;
    control.textContent = label;
    return control;
  }
  function section(titleText) {
    title.textContent = titleText;
    const list = document.createElement("div");
    list.className = "menu-list";
    content.replaceChildren(list);
    return list;
  }
  function renderColumnMenu() {
    const list = section(data.title || "Column");
    const rename = localButton("Rename column…");
    rename.addEventListener("click", () => renderColumnEditForm("rename"));
    const changeUrl = localButton("Change URL…");
    changeUrl.addEventListener("click", () => renderColumnEditForm("url"));
    list.append(rename, changeUrl, button("Open in external browser", "external", { id: data.id }));
    if (data.redditWidthHint) {
      const hint = document.createElement("p");
      hint.className = "hint";
      hint.textContent = "Reddit’s header, search and share controls may clip below about 520 logical px. Widen this column or use Focus mode.";
      list.append(hint);
    }
    list.append(button(data.focused ? "Restore all columns" : "Focus column", "focus", { id: data.id }));
    const duplicate = button("Duplicate column", "duplicate", { id: data.id });
    duplicate.disabled = data.columnCount >= 4;
    list.append(duplicate);
    const profile = document.createElement("label");
    profile.className = "field";
    profile.textContent = "Browser profile";
    const select = document.createElement("select");
    select.setAttribute("aria-label", "Browser profile");
    for (const item of data.profileChoices || []) {
      const option = document.createElement("option");
      option.value = item.id; option.textContent = item.name; option.selected = item.id === data.profileId;
      select.append(option);
    }
    select.addEventListener("change", () => route("profile", { id: data.id, profileId: select.value }));
    profile.append(select); list.append(profile);
    const close = button("Close column", "close-column", { id: data.id }, "action-button danger");
    close.disabled = data.columnCount <= 1;
    list.append(close);
    list.querySelector("button")?.focus();
  }
  function renderChoices() {
    const isColumns = data.kind === "column-select";
    const list = section(isColumns ? "Select a column" : "Choose workspace");
    for (const item of data.items || []) {
      const choice = button(item.name, "select", { id: item.id }, "choice");
      choice.setAttribute("aria-current", String(item.id === data.selectedId));
      list.append(choice);
    }
    list.querySelector('[aria-current="true"]')?.focus() || list.querySelector("button")?.focus();
  }
  function renderColumnEditForm(requestedMode) {
    const mode = requestedMode === "url" ? "url" : "rename";
    title.textContent = mode === "url" ? "Change column URL" : "Rename column";
    const form = document.createElement("form"); form.className = "form";
    const label = document.createElement("label"); label.className = "field";
    label.textContent = mode === "url" ? "Website URL" : "Column title";
    const input = document.createElement("input");
    input.type = mode === "url" ? "url" : "text";
    input.maxLength = mode === "url" ? 2048 : 48;
    input.required = true; input.autocomplete = "off";
    input.value = mode === "url" ? (data.url || "") : (data.title || "");
    label.append(input); form.append(label);
    const note = document.createElement("p"); note.className = "description";
    note.textContent = "Changes apply only to this column. URLs must be external HTTP or HTTPS addresses without embedded credentials.";
    form.append(note);
    const actions = document.createElement("div"); actions.className = "row";
    const save = document.createElement("button"); save.type = "submit"; save.className = "action-button primary"; save.textContent = "Save";
    const cancel = button("Cancel", "dismiss", {}, "action-button");
    actions.append(save, cancel); form.append(actions);
    form.addEventListener("submit", event => { event.preventDefault(); route(mode, { id: data.id, value: input.value.trim() }); });
    content.replaceChildren(form); input.focus(); input.select();
  }
  function renderColumnEdit() { renderColumnEditForm(data.mode); }
  function renderWorkspaceManager() {
    title.textContent = "Workspaces";
    const form = document.createElement("form"); form.className = "form";
    const label = document.createElement("label"); label.className = "field"; label.textContent = "Workspace name";
    const input = document.createElement("input"); input.type = "text"; input.maxLength = 48; input.autocomplete = "off"; input.placeholder = `Enter a name (current: ${data.name || "workspace"})`;
    label.append(input); form.append(label);
    const actions = document.createElement("div"); actions.className = "row";
    const submit = (labelText, action, className = "action-button") => {
      const control = document.createElement("button"); control.type = "button"; control.className = className; control.textContent = labelText;
      control.addEventListener("click", () => route(action, { id: data.id, value: input.value.trim() }));
      actions.append(control); return control;
    };
    const create = submit("Create", "create", "action-button primary");
    create.disabled = !data.canCreate;
    submit("Rename", "rename");
    submit("Duplicate", "duplicate");
    const remove = document.createElement("button"); remove.type = "button"; remove.className = "action-button danger"; remove.textContent = "Delete…";
    remove.disabled = !data.canDelete;
    remove.addEventListener("click", () => {
      const confirm = document.createElement("div"); confirm.className = "confirm-box";
      const message = document.createElement("p");
      message.textContent = `Delete “${data.name}”? Browser profiles and authenticated sessions will remain.`;
      const buttons = document.createElement("div"); buttons.className = "row";
      const cancel = document.createElement("button"); cancel.type = "button"; cancel.className = "action-button"; cancel.textContent = "Cancel";
      cancel.addEventListener("click", () => route("dismiss"));
      const confirmDelete = document.createElement("button"); confirmDelete.type = "button"; confirmDelete.className = "action-button danger"; confirmDelete.textContent = "Delete workspace";
      confirmDelete.addEventListener("click", () => route("delete", { id: data.id }));
      buttons.append(cancel, confirmDelete); confirm.append(message, buttons); content.replaceChildren(confirm); cancel.focus();
    });
    actions.append(remove);
    const note = document.createElement("p"); note.className = "description";
    note.textContent = "Workspace layout is stored locally. Browser profiles are shared separately and are never deleted with a workspace.";
    form.append(actions, note); content.replaceChildren(form); input.focus();
  }
  function renderAddColumn() {
    title.textContent = "Add a column";
    const presets = data.presets || {};
    const form = document.createElement("form"); form.className = "form";
    const kindLabel = document.createElement("label"); kindLabel.className = "field"; kindLabel.textContent = "Starting point";
    const kind = document.createElement("select"); kind.setAttribute("aria-label", "Starting point");
    for (const [id, name] of [["bluesky", "Bluesky"], ["reddit", "Reddit"], ["website", "Website"]]) {
      const option = document.createElement("option"); option.value = id; option.textContent = name; kind.append(option);
    }
    kindLabel.append(kind); form.append(kindLabel);
    const urlLabel = document.createElement("label"); urlLabel.className = "field"; urlLabel.textContent = "URL";
    const url = document.createElement("input"); url.type = "url"; url.maxLength = 2048; url.required = true; url.autocomplete = "off"; urlLabel.append(url); form.append(urlLabel);
    const titleLabel = document.createElement("label"); titleLabel.className = "field"; titleLabel.textContent = "Column title";
    const columnTitle = document.createElement("input"); columnTitle.type = "text"; columnTitle.maxLength = 48; columnTitle.required = true; columnTitle.autocomplete = "off"; titleLabel.append(columnTitle); form.append(titleLabel);
    const profileLabel = document.createElement("label"); profileLabel.className = "field"; profileLabel.textContent = "Browser profile";
    const profile = document.createElement("select"); profile.setAttribute("aria-label", "Browser profile");
    for (const item of data.profileChoices || []) { const option = document.createElement("option"); option.value=item.id; option.textContent=item.name; profile.append(option); }
    profileLabel.append(profile); form.append(profileLabel);
    const note = document.createElement("p"); note.className = "description"; note.textContent = "Original websites render in native WebViews. Presets select a URL and shared profile; no platform API is used."; form.append(note);
    const actions = document.createElement("div"); actions.className = "row";
    const add = document.createElement("button"); add.type = "submit"; add.className = "action-button primary"; add.textContent = "Add column"; actions.append(add); form.append(actions);
    const applyPreset = () => {
      const preset = presets[kind.value]; if (!preset) return;
      url.value = preset.url; columnTitle.value = preset.title; profile.value = preset.profileId;
    };
    kind.addEventListener("change", applyPreset);
    form.addEventListener("submit", event => {
      event.preventDefault(); route("add", { columnKind: kind.value, url: url.value.trim(), title: columnTitle.value.trim(), profileId: profile.value });
    });
    content.replaceChildren(form); applyPreset(); url.focus(); url.select();
  }

  try {
    document.body.dataset.theme = ["light", "dark", "system"].includes(data.theme) ? data.theme : "system";
    document.querySelector("#close-popup").addEventListener("click", () => route("dismiss"));
    document.addEventListener("keydown", event => {
      if (event.key === "Escape") { event.preventDefault(); route("dismiss"); }
    });
    switch (data.kind) {
      case "column-menu": renderColumnMenu(); break;
      case "workspace-select": case "column-select": renderChoices(); break;
      case "workspace-manager": renderWorkspaceManager(); break;
      case "add-column": renderAddColumn(); break;
      case "column-edit": renderColumnEdit(); break;
      default: throw new Error("Unsupported menu type");
    }
    if (!content.childElementCount) throw new Error("Menu has no content");
    content.hidden = false;
    fallback.hidden = true;
    window.__POLYDECK_POPUP_READY__ = true;
  } catch (_) {
    fallback.textContent = "The menu could not initialize. Close this window and try again.";
    fallback.hidden = false;
    content.hidden = true;
    window.__POLYDECK_POPUP_READY__ = false;
  }
})();
