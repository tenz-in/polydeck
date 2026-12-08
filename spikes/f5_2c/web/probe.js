window.addEventListener("DOMContentLoaded", () => {
  setTimeout(() => {
    const dynamic = document.createElement("article");
    dynamic.className = "fixture-card synthetic-promoted";
    dynamic.id = "promoted-dynamic";
    dynamic.textContent = "Synthetic sponsored post inserted after load";
    document.querySelector("#delayed").replaceWith(dynamic);

    const host = document.querySelector("#shadow-host");
    const shadow = host.attachShadow({ mode: "open" });
    const inner = document.createElement("article");
    inner.className = "fixture-card synthetic-promoted";
    inner.textContent = "Synthetic sponsored item inside Shadow DOM";
    shadow.append(inner);

    setTimeout(() => {
      const ids = ["ordinary", "promoted-static", "promoted-attribute", "promoted-dynamic"];
      const status = ids.map(id => {
        const element = document.getElementById(id);
        return `${id}: ${getComputedStyle(element).display}`;
      });
      status.push(`shadow-inner: ${getComputedStyle(inner).display}`);
      status.push(`shadow-host: ${getComputedStyle(host).display}`);
      document.querySelector("#results").textContent = status.join("\n");
      document.body.dataset.probeComplete = "true";
    }, 50);
  }, 1000);
});
