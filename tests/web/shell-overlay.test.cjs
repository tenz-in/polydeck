const test = require("node:test");
const assert = require("node:assert/strict");
const { clearBeforeNativeUi } = require("../../web/shell-overlay.js");

function classList(initial = []) {
  const values = new Set(initial);
  return {
    contains: name => values.has(name),
    remove: name => values.delete(name),
  };
}

test("clears expanded panels and legacy menus before native UI", async () => {
  const panel = { hidden: false };
  const menu = { open: true };
  const body = { classList: classList(["panel-open"]) };
  let resetCount = 0;

  const cleared = await clearBeforeNativeUi({
    panels: [panel],
    menus: [menu],
    body,
    resetNative: async () => { resetCount += 1; },
  });

  assert.equal(cleared, true);
  assert.equal(resetCount, 1);
  assert.equal(panel.hidden, true);
  assert.equal(menu.open, false);
  assert.equal(body.classList.contains("panel-open"), false);
});

test("does not invoke shell geometry reset when no legacy UI is open", async () => {
  let resetCount = 0;
  const cleared = await clearBeforeNativeUi({
    panels: [{ hidden: true }],
    menus: [{ open: false }],
    body: { classList: classList() },
    resetNative: async () => { resetCount += 1; },
  });

  assert.equal(cleared, false);
  assert.equal(resetCount, 0);
});

test("keeps state intact and rejects when native shell reset fails", async () => {
  const panel = { hidden: false };
  const menu = { open: true };
  const body = { classList: classList(["panel-open"]) };

  await assert.rejects(clearBeforeNativeUi({
    panels: [panel],
    menus: [menu],
    body,
    resetNative: async () => { throw new Error("reset failed"); },
  }), /reset failed/);

  assert.equal(panel.hidden, false);
  assert.equal(menu.open, true);
  assert.equal(body.classList.contains("panel-open"), true);
});
