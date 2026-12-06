const status = document.querySelector("#status");
const sites = ["site-a", "site-b", "site-c", "site-d"];
let activeSite = 0;
let visibleColumns = 4;
let dialogColumn = 0;
let dialogMode = "url";
let activePanel = null;
let panelReturnFocus = null;

function announce(message) { status.textContent = message; }
async function invoke(command, args = {}) { return window.__TAURI__.core.invoke(command, args); }
function setActiveSite(index) {
  activeSite = index;
  document.querySelectorAll(".column-header").forEach((header) => {
    const active = Number(header.dataset.column) === index;
    header.classList.toggle("is-active", active);
    header.querySelector(".column-select").setAttribute("aria-current", String(active));
  });
}


const savedTheme = localStorage.getItem("polydeck-shell-theme");
const initialTheme = ["light", "dark", "system"].includes(savedTheme) ? savedTheme : "system";
document.body.dataset.theme = initialTheme;
document.querySelectorAll('input[name="theme"]').forEach((input) => {
  input.checked = input.value === initialTheme;
  input.addEventListener("change", () => {
    document.body.dataset.theme = input.value;
    localStorage.setItem("polydeck-shell-theme", input.value);
    announce(`${input.value[0].toUpperCase()}${input.value.slice(1)} theme selected.`);
  });
});
const settingsPanel = document.querySelector("#settings-panel");
const columnPanel = document.querySelector("#column-form");
const columnForm = document.querySelector("#column-form");
const valueField = document.querySelector("#column-value");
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
document.querySelector("#settings-button").addEventListener("click", () => {
  openPanel(settingsPanel, settingsPanel.querySelector('input[name="theme"]:checked'));
});
document.querySelectorAll("[data-close-panel]").forEach((button) => button.addEventListener("click", closePanel));

async function openColumnDialog(mode, index) {
  dialogMode = mode;
  dialogColumn = index;
  const title = document.querySelector(`.column-title[data-title="${index}"]`);
  const urlLabels = mode === "url";
  document.querySelector("#column-dialog-title").textContent = urlLabels ? "Change column URL" : "Rename column";
  document.querySelector("#column-value-label").textContent = urlLabels ? "Website URL" : "Column title";
  valueField.type = urlLabels ? "url" : "text";
  valueField.placeholder = urlLabels ? "https://example.com" : "Column title";
  valueField.value = urlLabels ? "" : title.textContent;
  document.querySelector("#column-dialog-note").textContent = "Changes apply only to this column.";
  await openPanel(columnPanel, valueField);
}
columnForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  const value = valueField.value.trim();
  if (!value) { valueField.focus(); return; }
  if (dialogMode === "rename") {
    document.querySelector(`.column-title[data-title="${dialogColumn}"]`).textContent = value.slice(0, 48);
    document.querySelector(`.column-select[data-site="${dialogColumn}"]`).setAttribute("aria-label", `Select ${value.slice(0, 48)}`);
    announce(`Column renamed to ${value.slice(0, 48)}.`);
    await closePanel();
    return;
  }
  try {
    await invoke("navigate_site", { site: sites[dialogColumn], url: value });
    setActiveSite(dialogColumn);
    announce(`Navigating ${document.querySelector(`.column-title[data-title="${dialogColumn}"]`).textContent}.`);
    await closePanel();
  } catch (error) {
    document.querySelector("#column-dialog-note").textContent = `Navigation blocked: ${String(error)}`;
    valueField.focus();
  }
});

document.querySelectorAll("[data-site]").forEach((button) => button.addEventListener("click", async () => {
  const index = Number(button.dataset.site);
  try {
    await invoke("select_site", { index });
    setActiveSite(index);
    announce(`Selected column ${button.getAttribute("aria-label").replace("Select ", "")}.`);
  } catch (error) { announce(`Column selection failed: ${String(error)}`); }
}));

document.querySelector("#layout-button").addEventListener("click", async () => {
  const next = visibleColumns === 1 ? 2 : visibleColumns === 2 ? 4 : 1;
  try {
    await invoke("set_column_count", { count: next });
    visibleColumns = next;
    document.querySelector("#layout-count").textContent = String(next);
    announce(`${next} ${next === 1 ? "column" : "columns"} shown. Column widths are currently equal.`);
  } catch (error) { announce(`Layout change failed: ${String(error)}`); }
});
document.querySelector("#add-column").addEventListener("click", async () => {
  if (visibleColumns >= sites.length) { announce("All four available columns are shown."); return; }
  const next = visibleColumns + 1;
  try {
    await invoke("set_column_count", { count: next });
    visibleColumns = next;
    document.querySelector("#layout-count").textContent = String(next);
    announce(`Showing ${next} columns. Column creation and custom sizing are part of D2.`);
  } catch (error) { announce(`Could not show another column: ${String(error)}`); }
});

document.querySelectorAll("[data-menu]").forEach((button) => button.addEventListener("click", async () => {
  const index = Number(button.dataset.index);
  button.closest("details").open = false;
  if (button.dataset.menu === "rename" || button.dataset.menu === "url") {
    openColumnDialog(button.dataset.menu, index);
  }
}));

const narrowObserver = new ResizeObserver(([entry]) => {
  const width = entry.contentRect.width;
  document.body.classList.toggle("is-narrow", width < 900);
});
narrowObserver.observe(document.documentElement);

document.addEventListener("click", (event) => {
  document.querySelectorAll(".column-menu[open]").forEach((menu) => {
    if (!menu.contains(event.target)) menu.open = false;
  });
});
document.addEventListener("keydown", (event) => {
  if (!activePanel) return;
  if (event.key === "Escape") {
    event.preventDefault();
    closePanel();
    return;
  }
  if (event.key === "Tab") {
    const items = [...activePanel.querySelectorAll("button:not(:disabled), input:not(:disabled)")];
    const first = items[0];
    const last = items.at(-1);
    if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last?.focus(); }
    else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first?.focus(); }
  }
});
announce("Polydeck+ shell ready. Select a column or open settings.");
