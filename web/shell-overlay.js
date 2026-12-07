(function (root, factory) {
  const api = factory();
  root.PolydeckShellOverlay = api;
  if (typeof module === "object" && module.exports) module.exports = api;
})(typeof window === "undefined" ? globalThis : window, function () {
  async function clearBeforeNativeUi({ panels, menus, body, resetNative, force = false }) {
    const hasOpenPanel = panels.some(panel => !panel.hidden);
    const hasOpenMenu = menus.some(menu => menu.open);
    const hasOpenState = body.classList.contains("panel-open");
    if (!force && !hasOpenPanel && !hasOpenMenu && !hasOpenState) return false;

    // Only clear the DOM after Rust has restored the native shell geometry.
    // If that reset fails, callers must not stack a modal or native menu above
    // an expanded shell surface.
    await resetNative();
    panels.forEach(panel => { panel.hidden = true; });
    menus.forEach(menu => { menu.open = false; });
    body.classList.remove("panel-open");
    return true;
  }

  return { clearBeforeNativeUi };
});
