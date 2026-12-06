(() => {
  const entryList = document.querySelector("#entries");
  const heading = document.querySelector("#feed-title");
  const status = document.querySelector("#feed-status");
  const params = new URLSearchParams(location.search);
  const columnId = params.get("column") || "";
  const generation = Number(params.get("generation") || 0);
  function dateLabel(value) {
    if (!value) return "Date unavailable";
    const date = new Date(value);
    return Number.isNaN(date.valueOf()) ? value : date.toLocaleString();
  }
  window.__polydeckRender = payload => {
    if (payload.generation !== generation || !columnId) return;
    document.body.dataset.theme = ["light", "dark", "system"].includes(payload.theme) ? payload.theme : "system";
    heading.textContent = payload.source || "RSS / Atom feed";
    const details = [];
    if (payload.fetchedAt) details.push(`Updated ${dateLabel(new Date(payload.fetchedAt * 1000).toISOString())}`);
    if (payload.stale) details.push("Showing saved entries");
    if (payload.status) details.push(payload.status);
    status.textContent = details.join(" · ") || "Feed is ready";
    entryList.replaceChildren();
    for (const item of payload.entries || []) {
      const row = document.createElement("li"); row.className = "entry";
      const title = document.createElement(item.articleUrl ? "a" : "span");
      title.className = "entry-title"; title.textContent = item.title || "Untitled entry";
      if (item.articleUrl) {
        const action = new URL("https://tauri.localhost/rss-open");
        action.searchParams.set("column", columnId);
        action.searchParams.set("entry", item.stableId);
        action.searchParams.set("generation", String(generation));
        title.href = action.href;
      }
      row.append(title);
      const meta = document.createElement("p"); meta.className = "entry-meta";
      meta.textContent = [item.source, dateLabel(item.published)].filter(Boolean).join(" · ");
      row.append(meta);
      if (item.summaryText) { const summary = document.createElement("p"); summary.className = "entry-summary"; summary.textContent = item.summaryText; row.append(summary); }
      else if (item.summaryHtmlOmitted) { const omitted = document.createElement("span"); omitted.className = "omitted"; omitted.textContent = "HTML summary omitted"; row.append(omitted); }
      entryList.append(row);
    }
    if (!entryList.childElementCount) { const empty = document.createElement("li"); empty.className = "empty"; empty.textContent = payload.status || "No feed entries are cached yet. Use Refresh to load this feed."; entryList.append(empty); }
  };
})();
