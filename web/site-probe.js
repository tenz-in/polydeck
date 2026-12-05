const slot = window.__POLYDECK_SLOT__ || "site-a";
const bootId = window.__POLYDECK_BOOT_ID__ || "unknown";
const profile = ["site-a", "site-b"].includes(slot) ? "shared" : "isolated";
const ownKey = `polydeck-phase-c-marker:${slot}`;
const peerSlots = profile === "shared" ? ["site-a", "site-b"] : ["site-c", "site-d"];
const otherSlots = profile === "shared" ? ["site-c", "site-d"] : ["site-a", "site-b"];
const storageResult = document.querySelector("#storage-result");
const aclResult = document.querySelector("#acl-result");
const runtimeProbeResult = document.querySelector("#runtime-probe-result");

document.querySelector("#popup-probe").addEventListener("click", () => {
  const popup = window.open("https://example.org/", "_blank");
  if (popup === null) {
    runtimeProbeResult.textContent = "OBSERVED: popup window was not returned; verify no native popup view appeared.";
    runtimeProbeResult.className = "pending";
  } else {
    popup.close();
    runtimeProbeResult.textContent = "FAIL: popup window was returned despite the native deny callback.";
    runtimeProbeResult.className = "failure";
  }
});

document.querySelector("#permission-probe").addEventListener("click", () => {
  if (!navigator.geolocation) {
    runtimeProbeResult.textContent = "PENDING: geolocation is unavailable in this WebView.";
    runtimeProbeResult.className = "pending";
    return;
  }
  navigator.geolocation.getCurrentPosition(
    () => {
      runtimeProbeResult.textContent = "FAIL: the location permission request was granted.";
      runtimeProbeResult.className = "failure";
    },
    (error) => {
      runtimeProbeResult.textContent = `OBSERVED: location request rejected (${error.message}); no permission was granted.`;
      runtimeProbeResult.className = "success";
    },
  );
});

document.querySelector("#local-resource-probe").addEventListener("click", () => {
  const original = window.location.href;
  window.location.assign("file:///C:/polydeck-phase-c-file-probe-does-not-exist.txt");
  window.setTimeout(() => {
    if (window.location.href === original) {
      runtimeProbeResult.textContent = "OBSERVED: local-file navigation did not replace the fixture page.";
      runtimeProbeResult.className = "success";
    } else {
      runtimeProbeResult.textContent = "FAIL: the child navigated to a local file URL.";
      runtimeProbeResult.className = "failure";
    }
  }, 250);
});

document.querySelector("#slot-badge").textContent = `${slot.toUpperCase()} · ${profile.toUpperCase()} PROFILE`;
document.querySelector("#fixture-title").textContent = `Native child ${slot.toUpperCase()}`;
document.querySelector("#profile-note").textContent = `Stable profile identifier: ${profile}. Restart marker: ${bootId}.`;

let oldMarker = null;
try {
  oldMarker = localStorage.getItem(ownKey);
  if (oldMarker === null) {
    localStorage.setItem(ownKey, `${slot}@${bootId}`);
  }
} catch (error) {
  storageResult.textContent = `FAIL: local profile storage unavailable (${String(error)})`;
  storageResult.classList.add("failure");
}

if (!storageResult.classList.contains("failure")) {
  const started = Date.now();
  const poll = window.setInterval(() => {
    const present = peerSlots.filter((peer) => localStorage.getItem(`polydeck-phase-c-marker:${peer}`) !== null);
    const leaked = otherSlots.filter((other) => localStorage.getItem(`polydeck-phase-c-marker:${other}`) !== null);
    const restarted = oldMarker !== null && !oldMarker.endsWith(`@${bootId}`);
    if (leaked.length > 0) {
      storageResult.textContent = `FAIL: ${profile} profile can read other-profile markers: ${leaked.join(", ")}`;
      storageResult.classList.add("failure");
      window.clearInterval(poll);
    } else if (present.length === peerSlots.length) {
      storageResult.textContent = `PASS: ${profile} profile sees ${present.join(" + ")}; ${restarted ? "marker persisted across app restart" : "restart persistence pending"}.`;
      storageResult.classList.add(restarted ? "success" : "pending");
      window.clearInterval(poll);
    } else if (Date.now() - started > 2500) {
      storageResult.textContent = `PENDING: saw ${present.join(", ") || "no peer markers"}; other view may still be loading.`;
      storageResult.classList.add("pending");
      window.clearInterval(poll);
    }
  }, 150);
}

if (!window.__TAURI__?.core?.invoke) {
  aclResult.textContent = "PENDING: Tauri invoke API is not exposed in this child.";
  aclResult.classList.add("pending");
} else {
  const probes = [
    ["shell_probe", {}],
    ["set_column_count", { count: 1 }],
    ["select_site", { index: 0 }],
    ["navigate_site", { site: slot, url: "https://example.org/" }],
  ];
  Promise.all(probes.map(async ([command, args]) => {
    try {
      await window.__TAURI__.core.invoke(command, args);
      return { command, allowed: true };
    } catch {
      return { command, allowed: false };
    }
  })).then((results) => {
    const allowed = results.filter((result) => result.allowed).map((result) => result.command);
    if (allowed.length > 0) {
      aclResult.textContent = `FAIL: ${slot} invoked shell commands: ${allowed.join(", ")}`;
      aclResult.classList.add("failure");
    } else {
      aclResult.textContent = `PASS: all ${results.length} shell commands denied to ${slot}.`;
      aclResult.classList.add("success");
    }
  });
}
