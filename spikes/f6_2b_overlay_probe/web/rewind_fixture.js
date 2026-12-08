(() => {
  const params = new URLSearchParams(location.search);
  const view = Math.max(1, Math.min(4, Number(params.get("view")) || 1));
  const kind = ["static long page", "dynamic synthetic feed", "nested scroll container", "independent static page"][view - 1];
  document.getElementById("kind").textContent = `VIEW ${view} — ${kind}`;
  if (view === 1) {
    window.__polydeckF62MainMarker = "page-global-only";
    document.documentElement.dataset.polydeckF62Shared = "shared-dom-marker";
    document.documentElement.dataset.polydeckF62PatchCalls = "0";
    window.scrollBy = () => {
      const current = Number(document.documentElement.dataset.polydeckF62PatchCalls || "0");
      document.documentElement.dataset.polydeckF62PatchCalls = String(current + 1);
    };
  }
  const feed = document.getElementById("feed");
  const nested = view === 3;
  document.body.classList.toggle("nested-fixture", nested);
  document.getElementById("reload").addEventListener("click", () => location.reload());
  const append = (number, parent = feed) => {
    const item = document.createElement("article");
    item.className = "post";
    item.dataset.syntheticId = `view-${view}-item-${number}`;
    item.innerHTML = `<h2>Synthetic item ${number}</h2><p>Fixture-only paragraph ${number}. No external site content is used.</p><p>Column ${view} remains an independent native WebView.</p>`;
    parent.append(item);
  };
  let nestedBox;
  if (nested) {
    nestedBox = document.createElement("section");
    nestedBox.className = "nested";
    nestedBox.setAttribute("aria-label", "Nested synthetic scrolling area");
    feed.append(nestedBox);
  }
  const initialCount = view === 1 ? 80 : view === 2 ? 28 : 160;
  for (let n = 1; n <= initialCount; n++) append(n, nestedBox || feed);

  let appended = 28;
  let scrollEvents = 0;
  const status = document.getElementById("status");
  const report = () => {
    scrollEvents++;
    if (view === 2 && window.scrollY + innerHeight >= document.documentElement.scrollHeight - 900 && appended < 200) {
      const end = Math.min(200, appended + 20);
      while (appended < end) append(++appended);
    }
    const position = nested ? Math.round(nestedBox.scrollTop) : Math.round(window.scrollY);
    status.textContent = `scroll=${position}px; events=${scrollEvents}; items=${nested ? nestedBox.childElementCount : feed.childElementCount}`;
    document.title = `view-${view};scroll=${position};events=${scrollEvents}`;
  };
  addEventListener("scroll", report, { passive: true });
  if (nested) nestedBox.addEventListener("scroll", report, { passive: true });
  report();
})();
