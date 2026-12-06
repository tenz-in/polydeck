const params = new URLSearchParams(location.search);
const theme = params.get("theme");
const toolbarVisible = params.get("toolbar") !== "false";
window.__POLYDECK_SETTINGS_READY__ = false;
document.body.dataset.theme = ["light", "dark", "system"].includes(theme) ? theme : "system";
document.querySelectorAll("[data-theme-choice]").forEach(button => {
  button.setAttribute("aria-checked", String(button.dataset.themeChoice === document.body.dataset.theme));
  button.addEventListener("click", () => act("theme", button.dataset.themeChoice));
});
const toolbar = document.querySelector("#toolbar");
toolbar.textContent = toolbarVisible ? "Hide workspace controls" : "Show workspace controls";
toolbar.addEventListener("click", () => act(toolbarVisible ? "hide-toolbar" : "show-toolbar"));
function act(action, value) {
  const query = new URLSearchParams({ action });
  if (value) query.set("value", value);
  location.href = `https://tauri.localhost/settings-action?${query}`;
}
document.querySelector("#close").addEventListener("click", () => act("close"));
document.addEventListener("keydown", event => {
  if (event.key === "Escape") { event.preventDefault(); act("close"); }
});
document.querySelector("#settings-content").hidden = false;
document.querySelector("#settings-fallback").hidden = true;
document.querySelector("#close").focus();
window.__POLYDECK_SETTINGS_READY__ = true;
