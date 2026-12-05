const result = document.querySelector("#probe-result");

if (!window.__TAURI__?.core?.invoke) {
  result.textContent = "PENDING: no Tauri invoke API exposed in this child";
} else {
  window.__TAURI__.core.invoke("shell_probe")
    .then(() => {
      result.textContent = "FAIL: untrusted site label invoked the shell command";
      result.classList.add("failure");
    })
    .catch((error) => {
      result.textContent = `PASS: shell command denied to site-a (${String(error)})`;
      result.classList.add("success");
    });
}
