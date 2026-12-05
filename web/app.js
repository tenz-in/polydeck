const status = document.querySelector("#status");

document.querySelector("#probe").addEventListener("click", async () => {
  try {
    const result = await window.__TAURI__.core.invoke("shell_probe");
    status.textContent = `Local command allowed: ${result}`;
  } catch (error) {
    status.textContent = `Local command failed: ${String(error)}`;
  }
});

document.querySelector("#blocked-nav").addEventListener("click", () => {
  status.textContent = "External navigation requested; shell guard should cancel it.";
  window.location.assign("https://example.org/");
});

status.textContent = `Local shell loaded at ${window.location.origin}`;
