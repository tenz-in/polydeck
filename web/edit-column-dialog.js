const params = new URLSearchParams(location.search);
const columnId = params.get("id");
const form = document.querySelector("#edit-form");
const titleInput = document.querySelector("#column-title");
const urlInput = document.querySelector("#column-url");
const error = document.querySelector("#form-error");
const save = document.querySelector("#save");

function invoke(command, args = {}) { return window.__TAURI__.core.invoke(command, args); }
function showError(message) {
  error.textContent = message;
  error.hidden = false;
}
async function closeDialog() {
  try { await invoke("close_edit_column_dialog"); }
  catch (failure) { showError(`Could not close this dialog: ${String(failure)}`); }
}

document.querySelector("#cancel").addEventListener("click", closeDialog);
document.querySelector("#error-close").addEventListener("click", closeDialog);
document.addEventListener("keydown", event => {
  if (event.key === "Escape") { event.preventDefault(); closeDialog(); }
});
form.addEventListener("submit", async event => {
  event.preventDefault();
  error.hidden = true;
  save.disabled = true;
  try {
    await invoke("save_edit_column_dialog", {
      id: columnId,
      title: titleInput.value.trim(),
      url: urlInput.value.trim(),
    });
  } catch (failure) {
    showError(String(failure));
    save.disabled = false;
    titleInput.focus();
  }
});

async function initialize() {
  try {
    if (!columnId) throw new Error("The selected column was not identified.");
    const column = await invoke("get_edit_column_dialog_data", { id: columnId });
    document.body.dataset.theme = ["light", "dark", "system"].includes(column.theme) ? column.theme : "system";
    titleInput.value = column.title;
    urlInput.value = column.url;
    titleInput.focus();
    await invoke("edit_column_dialog_ready");
  } catch (failure) {
    form.hidden = true;
    document.querySelector("#initialization-error").hidden = false;
    await invoke("edit_column_dialog_ready").catch(() => {});
    document.querySelector("#error-close").focus();
  }
}

initialize();
