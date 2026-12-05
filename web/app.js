const status = document.querySelector("#status");
const sites = ["site-a", "site-b", "site-c", "site-d"];
let activeSite = 0;
const recentlyClosedSites = [];

function showStatus(message) {
  status.textContent = message;
}

async function invoke(command, args = {}) {
  return window.__TAURI__.core.invoke(command, args);
}

document.querySelectorAll("[data-count]").forEach((button) => {
  button.addEventListener("click", async () => {
    const count = Number(button.dataset.count);
    try {
      await invoke("set_column_count", { count });
      document.querySelectorAll("[data-count]").forEach((item) => item.classList.toggle("active", item === button));
      showStatus(`Showing ${count} column${count === 1 ? "" : "s"}. Resize below 900 px to switch to the selected site.`);
    } catch (error) {
      showStatus(`Layout update failed: ${String(error)}`);
    }
  });
});

document.querySelectorAll("[data-site]").forEach((button) => {
  button.addEventListener("click", async () => {
    activeSite = Number(button.dataset.site);
    try {
      await invoke("select_site", { index: activeSite });
      document.querySelectorAll("[data-site]").forEach((item) => item.classList.toggle("active", item === button));
      document.querySelector("#active-label").textContent = String.fromCharCode(65 + activeSite);
      showStatus(`Active site ${String.fromCharCode(65 + activeSite)}. Shared profile: A/B · isolated profile: C/D.`);
    } catch (error) {
      showStatus(`Site selection failed: ${String(error)}`);
    }
  });
});

function setActiveSite(index) {
  activeSite = index;
  document.querySelectorAll("[data-site]").forEach((item) => {
    item.classList.toggle("active", Number(item.dataset.site) === index);
  });
  document.querySelector("#active-label").textContent = String.fromCharCode(65 + index);
}

document.querySelector("#close-site").addEventListener("click", async () => {
  const closedSite = activeSite;
  try {
    const next = await invoke("close_site", { site: sites[closedSite] });
    recentlyClosedSites.push(closedSite);
    setActiveSite(next);
    showStatus(`Closed native view; active site is now ${String.fromCharCode(65 + next)}.`);
  } catch (error) {
    showStatus(`Close failed: ${String(error)}`);
  }
});

document.querySelector("#restore-site").addEventListener("click", async () => {
  const index = recentlyClosedSites.pop();
  if (index === undefined) {
    showStatus("No recently closed native view is available to restore.");
    return;
  }
  try {
    await invoke("restore_site", { site: sites[index] });
    setActiveSite(index);
    showStatus(`Restored native view ${String.fromCharCode(65 + index)} with its stable profile.`);
  } catch (error) {
    recentlyClosedSites.push(index);
    showStatus(`Restore failed: ${String(error)}`);
  }
});

document.querySelector("#move-site-first").addEventListener("click", async () => {
  try {
    await invoke("move_site_to_first", { index: activeSite });
    showStatus(`Moved site ${String.fromCharCode(65 + activeSite)} to the first column.`);
  } catch (error) {
    showStatus(`Reorder failed: ${String(error)}`);
  }
});

document.querySelector("#lifecycle-soak").addEventListener("click", async (event) => {
  const button = event.currentTarget;
  if (button.disabled) return;
  button.disabled = true;
  const started = performance.now();
  const withDeadline = (promise, label) => Promise.race([
    promise,
    new Promise((_, reject) => setTimeout(() => reject(new Error(`${label} exceeded 8 seconds (possible deadlock)`)), 8000)),
  ]);
  try {
    for (let cycle = 1; cycle <= 25; cycle += 1) {
      await withDeadline(invoke("close_site", { site: "site-d" }), `close cycle ${cycle}`);
      await withDeadline(invoke("restore_site", { site: "site-d" }), `restore cycle ${cycle}`);
      await withDeadline(invoke("move_site_to_first", { index: 3 }), `reorder D cycle ${cycle}`);
      await withDeadline(invoke("move_site_to_first", { index: 0 }), `reorder A cycle ${cycle}`);
      showStatus(`Lifecycle soak: ${cycle}/25 cycles passed.`);
    }
    showStatus(`PASS: 25 close/restore cycles and 50 reorder operations completed in ${(performance.now() - started).toFixed(0)} ms; all native calls returned before their 8 second deadlines.`);
  } catch (error) {
    showStatus(`FAIL: lifecycle soak stopped: ${String(error)}`);
  } finally {
    button.disabled = false;
  }
});

document.querySelector("#navigate-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  const input = document.querySelector("#address");
  try {
    const normalized = await invoke("navigate_site", { site: sites[activeSite], url: input.value });
    input.value = normalized;
    showStatus(`Navigating site ${String.fromCharCode(65 + activeSite)} to ${normalized}`);
  } catch (error) {
    showStatus(`Navigation blocked: ${String(error)}`);
  }
});

document.querySelector("#shell-probe").addEventListener("click", async () => {
  try {
    const result = await invoke("shell_probe");
    showStatus(`Shell capability confirmed: ${result}`);
  } catch (error) {
    showStatus(`Shell command failed: ${String(error)}`);
  }
});

document.querySelector("#shell-nav-probe").addEventListener("click", () => {
  showStatus("External shell navigation requested; the native origin guard should cancel it.");
  window.location.assign("https://example.org/");
});

document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    document.querySelector("#address").blur();
  }
});

showStatus(`Local shell loaded at ${window.location.origin}. Four fixtures use stable shared and isolated profile IDs.`);
