const slot = window.__POLYDECK_SLOT__ || "site-a";
const evaluationMatch = /^(?:evaluation|review)-column-(\d+)$/.exec(slot);
const reviewColumn = /^review-column-\d+$/.test(slot);
const rewindFixtureMode = window.__POLYDECK_REWIND_FIXTURE_MODE__ || "static";
if (reviewColumn) {
  document.documentElement.classList.add("rewind-review-mode");
}
if (reviewColumn && slot === "review-column-2" && rewindFixtureMode === "nested") {
  document.documentElement.classList.add("rewind-review-nested");
}
const bootId = window.__POLYDECK_BOOT_ID__ || "unknown";
const profile = window.__POLYDECK_PROFILE__ || (["site-a", "site-b"].includes(slot) ? "shared" : "isolated");
const ownKey = `polydeck-d2-profile:${profile}:${slot}`;
const peerPrefix = `polydeck-d2-profile:${profile}:`;
const otherPrefix = `polydeck-d2-profile:${profile === "shared" ? "isolated" : "shared"}:`;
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

document.querySelector("#slot-badge").textContent = evaluationMatch
  ? `SYNTHETIC FIXTURE ${evaluationMatch[1]} OF 8 · DISPOSABLE`
  : `${slot.toUpperCase()} · ${profile.toUpperCase()} PROFILE`;
document.querySelector("#fixture-title").textContent = evaluationMatch
  ? `Synthetic fixture ${evaluationMatch[1]} of 8`
  : `Native child ${slot.toUpperCase()}`;
document.querySelector("#profile-note").textContent = `Stable profile identifier: ${profile}. Restart marker: ${bootId}.`;

// Editable F4/F6 review runs use this bundled local document to exercise real
// native WebView scrolling without contacting an external site or profile.
if (reviewColumn) {
  const rewindFixture = document.createElement("section");
  rewindFixture.className = "rewind-review-fixture";
  rewindFixture.setAttribute("aria-label", "Synthetic Rewind scroll fixture");
  const heading = document.createElement("h2");
  heading.textContent = `Synthetic Rewind feed · local fixture${rewindFixtureMode === "static" ? "" : ` · ${rewindFixtureMode} mode`}`;
  rewindFixture.append(heading);
  const appendSyntheticItems = (first, count) => {
    for (let index = first; index < first + count; index += 1) {
      const item = document.createElement("article");
      const title = document.createElement("h3");
      title.textContent = `Synthetic item ${String(index).padStart(3, "0")}`;
      const summary = document.createElement("p");
      summary.textContent = "Bundled placeholder content for bounded scroll and overlay runtime testing.";
      item.append(title, summary);
      rewindFixture.append(item);
    }
  };
  appendSyntheticItems(1, 120);
  document.querySelector("main").append(rewindFixture);

  if (slot === "review-column-2" && rewindFixtureMode === "dynamic") {
    let loadedChunks = 0;
    let loadPending = false;
    window.addEventListener("scroll", () => {
      const root = document.scrollingElement;
      if (loadPending || loadedChunks >= 2 || !root) return;
      if (root.scrollTop + window.innerHeight < root.scrollHeight - 160) return;
      loadPending = true;
      const first = 121 + loadedChunks * 30;
      loadedChunks += 1;
      window.setTimeout(() => {
        appendSyntheticItems(first, 30);
        loadPending = false;
      }, 650);
    }, { passive: true });
  }
}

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
    const present = Object.keys(localStorage).filter((key) => key.startsWith(peerPrefix));
    const leaked = Object.keys(localStorage).filter((key) => key.startsWith(otherPrefix));
    const restarted = oldMarker !== null && !oldMarker.endsWith(`@${bootId}`);
    if (leaked.length > 0) {
      storageResult.textContent = `FAIL: ${profile} profile can read other-profile markers: ${leaked.join(", ")}`;
      storageResult.classList.add("failure");
      window.clearInterval(poll);
    } else if (present.length >= 2) {
      storageResult.textContent = `PASS: ${profile} profile shares ${present.map((key) => key.slice(peerPrefix.length)).join(" + ")}; ${restarted ? "marker persisted across app restart" : "restart persistence pending"}.`;
      storageResult.classList.add(restarted ? "success" : "pending");
      window.clearInterval(poll);
  } else if (Date.now() - started > 2500) {
      storageResult.textContent = `PENDING: saw ${present.length} ${profile} profile marker(s); another view may still be loading.`;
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
