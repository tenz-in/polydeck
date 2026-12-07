// F3.1C local-only semantic-anchor experiment. This starts a disposable
// headless Edge process, uses loopback CDP, and never connects to Polydeck.
import fs from 'node:fs';
import net from 'node:net';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, '..', '..');
const outRoot = path.join(repo, 'target', 'f3_1c');
const fixturePath = path.join(repo, 'spikes', 'f3_1b', 'fixtures', 'feed.html');
const fixtureBase = pathToFileURL(fixturePath).href;
const probeSource = fs.readFileSync(path.join(repo, 'spikes', 'f3_1b', 'anchor_probe.js'), 'utf8');
const edge = process.env.POLYDECK_F3_BROWSER
  || 'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\158.0.4370.61\\msedge.exe';
const limits = Object.freeze({ operationTimeoutMs: 5000, startupTimeoutMs: 12000, closeTimeoutMs: 10000, olderLoadChunks: 2 });
const results = [];
const activeSessions = [];
const validationFixtures = [
  null,
  { v: 1, id: 'javascript:alert(1)', viewportRatio: 0.5 },
  { v: 1, id: `https://fixture.invalid/posts/${'x'.repeat(2100)}`, viewportRatio: 0.5 },
  { v: 1, id: 'https://fixture.invalid/posts/item-040', viewportRatio: 2 },
  { v: 1, id: 'https://evil.invalid/posts/item-040', viewportRatio: 0.5 },
  { v: 1, id: 'https://fixture.invalid/posts/item-040', viewportRatio: 0.5, title: 'unexpected' },
];
const validFixtureRecord = { v: 1, id: 'https://fixture.invalid/posts/item-040', viewportRatio: 0.3 };

fs.mkdirSync(outRoot, { recursive: true });

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const fixtureUrl = (query = '') => `${fixtureBase}${query ? `?${query}` : ''}`;

function validateAnchor(value) {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return { ok: false, reason: 'not-object' };
  if (Object.keys(value).sort().join(',') !== 'id,v,viewportRatio') return { ok: false, reason: 'unexpected-shape' };
  if (value.v !== 1 || typeof value.id !== 'string' || value.id.length < 1 || value.id.length > 2048) {
    return { ok: false, reason: 'invalid-fields' };
  }
  let url;
  try { url = new URL(value.id); } catch { return { ok: false, reason: 'invalid-url' }; }
  if (url.origin !== 'https://fixture.invalid' || url.protocol !== 'https:' || url.username || url.password
    || !/^\/posts\/[A-Za-z0-9_-]{1,128}$/.test(url.pathname) || url.search || url.hash) {
    return { ok: false, reason: 'disallowed-identifier' };
  }
  if (!Number.isFinite(value.viewportRatio) || value.viewportRatio < 0 || value.viewportRatio > 1) {
    return { ok: false, reason: 'invalid-geometry' };
  }
  return { ok: true };
}

async function findFreeLoopbackPort() {
  const server = net.createServer();
  await new Promise((resolve, reject) => server.once('error', reject).listen(0, '127.0.0.1', resolve));
  const port = server.address().port;
  await new Promise((resolve) => server.close(resolve));
  return port;
}

async function waitForDebugEndpoint(port, child, output) {
  const deadline = Date.now() + limits.startupTimeoutMs;
  while (Date.now() < deadline) {
    if (child.exitCode !== null) throw new Error(`browser exited before DevTools startup (exit=${child.exitCode}; output=${output() || '(empty)'})`);
    try {
      const response = await fetch(`http://127.0.0.1:${port}/json/version`, { signal: AbortSignal.timeout(300) });
      if (response.ok) return await response.json();
    } catch {}
    await delay(50);
  }
  throw new Error(`timed out waiting for loopback DevTools endpoint on ${port} (output=${output() || '(empty)'})`);
}

async function connectCdp(endpoint) {
  const socket = new WebSocket(endpoint);
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true });
    socket.addEventListener('error', () => reject(new Error('loopback CDP WebSocket connection failed')), { once: true });
    setTimeout(() => reject(new Error('loopback CDP WebSocket timeout')), 5000).unref();
  });
  let nextId = 0;
  const pending = new Map();
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data);
    if (!message.id || !pending.has(message.id)) return;
    const entry = pending.get(message.id);
    pending.delete(message.id);
    if (message.error) entry.reject(new Error(message.error.message || 'CDP method failed'));
    else entry.resolve(message.result || {});
  });
  const call = (method, params = {}, timeoutMs = limits.operationTimeoutMs) => new Promise((resolve, reject) => {
    const id = ++nextId;
    const timer = setTimeout(() => {
      if (pending.delete(id)) reject(new Error(`CDP timeout: ${method}`));
    }, timeoutMs);
    pending.set(id, { resolve: (value) => { clearTimeout(timer); resolve(value); }, reject: (error) => { clearTimeout(timer); reject(error); } });
    socket.send(JSON.stringify({ id, method, params }));
  });
  return { socket, call };
}

async function startBrowser(label, url) {
  const profile = fs.mkdtempSync(path.join(outRoot, `${label}-profile-`));
  const port = await findFreeLoopbackPort();
  const args = [
    '--headless=new', '--disable-gpu', '--no-first-run', '--no-default-browser-check',
    '--disable-extensions', '--disable-background-networking', '--disable-component-update',
    '--enable-logging=stderr', '--v=1', '--remote-debugging-address=127.0.0.1', `--remote-debugging-port=${port}`,
    `--user-data-dir=${profile}`, '--window-size=1000,760', url,
  ];
  const child = spawn(edge, args, { stdio: ['ignore', 'pipe', 'pipe'], windowsHide: true });
  let out = '';
  child.stdout.on('data', (part) => { out = `${out}${part}`.slice(-8000); });
  child.stderr.on('data', (part) => { out = `${out}${part}`.slice(-8000); });
  try {
    const version = await waitForDebugEndpoint(port, child, () => out);
    const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const page = list.find((item) => item.type === 'page' && item.url.startsWith(fixtureBase));
    if (!page?.webSocketDebuggerUrl) throw new Error('fixture page CDP target not found');
    const pageCdp = await connectCdp(page.webSocketDebuggerUrl);
    const browserPath = new URL(version.webSocketDebuggerUrl).pathname;
    const browserCdp = await connectCdp(`ws://127.0.0.1:${port}${browserPath}`);
    await pageCdp.call('Page.enable');
    await pageCdp.call('Runtime.enable');
    const session = { profile, port, child, pageCdp, browserCdp, profilePath: profile, closed: false };
    activeSessions.push(session);
    await waitForFixtureReady(session);
    return session;
  } catch (error) {
    // No force termination and no profile deletion: the process-family state
    // must be inspected before any cleanup. This profile contains fixture data only.
    throw new Error(`${label}: ${error.message}; disposable profile retained at ${profile}`);
  }
}

async function closeBrowser(browser) {
  if (browser.closed) return { rootExitCode: browser.child.exitCode, profileRetained: true };
  await browser.browserCdp.call('Browser.close').catch(() => {});
  const deadline = Date.now() + limits.closeTimeoutMs;
  while (Date.now() < deadline && browser.child.exitCode === null) await delay(50);
  browser.pageCdp.socket.close();
  browser.browserCdp.socket.close();
  browser.closed = true;
  if (browser.child.exitCode === null) throw new Error(`browser root process did not exit within ${limits.closeTimeoutMs}ms; profile retained at ${browser.profilePath}`);
  return { rootExitCode: browser.child.exitCode, profileRetained: true };
}

async function currentFrame(browser) {
  const tree = await browser.pageCdp.call('Page.getFrameTree');
  return tree.frameTree.frame;
}

async function waitForFixtureReady(browser) {
  const deadline = Date.now() + 8000;
  while (Date.now() < deadline) {
    const response = await browser.pageCdp.call('Runtime.evaluate', {
      expression: `document.readyState === 'complete' && typeof window.fixtureOps === 'object'`,
      returnByValue: true, includeCommandLineAPI: false,
    }).catch(() => null);
    if (response?.result?.value === true) return;
    await delay(50);
  }
  throw new Error('synthetic fixture did not finish loading');
}

async function newIsolatedContext(browser, expectedLoaderId = undefined) {
  const frame = await currentFrame(browser);
  if (!frame.url.startsWith(fixtureBase) || (expectedLoaderId && frame.loaderId !== expectedLoaderId)) {
    throw new Error('fixture origin or document generation changed');
  }
  const created = await browser.pageCdp.call('Page.createIsolatedWorld', {
    frameId: frame.id, worldName: 'PolydeckF31CAnchorProbe', grantUniveralAccess: false,
  });
  const contextId = created.executionContextId;
  const evalIn = async (expression, usePageWorld = false) => {
    const operationFrame = await currentFrame(browser);
    if (operationFrame.loaderId !== frame.loaderId || operationFrame.url !== frame.url) {
      throw new Error('discarded probe operation for stale document generation');
    }
    let response;
    try {
      const params = {
        expression, awaitPromise: true, returnByValue: true,
        userGesture: false, includeCommandLineAPI: false,
      };
      if (!usePageWorld) params.contextId = contextId;
      response = await browser.pageCdp.call('Runtime.evaluate', params);
    } catch (error) {
      if (error.message.startsWith('CDP timeout: Runtime.evaluate')) {
        await browser.pageCdp.call('Runtime.terminateExecution', {}, 1000).catch(() => {});
      }
      throw error;
    }
    if (response.exceptionDetails) throw new Error(`evaluation exception: ${response.exceptionDetails.text || 'unknown'}`);
    const completedFrame = await currentFrame(browser);
    if (completedFrame.loaderId !== frame.loaderId || completedFrame.url !== frame.url) {
      throw new Error('discarded stale page-derived result after navigation');
    }
    return response.result?.value;
  };
  const probe = await evalIn(`(${probeSource})`);
  const mainWorld = await evalIn(`({probeGlobal:typeof window.__f31cProbeMarker,pageGlobal:window.fixturePageMarker,hostInvoke:typeof window.__TAURI_INTERNALS__})`, true);
  if (!probe || probe.protocol !== 'file:' || probe.pageGlobalVisible !== false
    || mainWorld.probeGlobal !== 'undefined' || mainWorld.hostInvoke !== 'undefined') {
    throw new Error('isolated-world globals/capability assertion failed');
  }
  return { frame, contextId, evalIn, probe };
}

async function waitForNewDocument(browser, oldLoaderId) {
  const deadline = Date.now() + 8000;
  while (Date.now() < deadline) {
    const frame = await currentFrame(browser);
    if (frame.loaderId && frame.loaderId !== oldLoaderId && frame.url.startsWith(fixtureBase)) {
      await waitForFixtureReady(browser);
      return frame;
    }
    await delay(50);
  }
  throw new Error('new fixture document generation did not appear');
}

async function navigateFixture(browser, query) {
  const old = await currentFrame(browser);
  await browser.pageCdp.call('Page.navigate', { url: fixtureUrl(query) });
  return await waitForNewDocument(browser, old.loaderId);
}

async function evalMain(browser, expression) {
  let response;
  try {
    response = await browser.pageCdp.call('Runtime.evaluate', {
      expression, awaitPromise: true, returnByValue: true, userGesture: false, includeCommandLineAPI: false,
    });
  } catch (error) {
    if (error.message.startsWith('CDP timeout: Runtime.evaluate')) {
      await browser.pageCdp.call('Runtime.terminateExecution', {}, 1000).catch(() => {});
    }
    throw error;
  }
  if (response.exceptionDetails) throw new Error(`fixture-control exception: ${response.exceptionDetails.text || 'unknown'}`);
  return response.result?.value;
}

function anchorRecord(result) {
  if (!result || result.status !== 'captured') throw new Error(`capture rejected: ${result?.status || 'no result'}`);
  const record = { v: 1, id: result.id, viewportRatio: result.viewportRatio };
  const checked = validateAnchor(record);
  if (!checked.ok) throw new Error(`host rejected page-derived anchor: ${checked.reason}`);
  return record;
}

async function freshCapture(browser, query, item = 'item-040') {
  const frame = await navigateFixture(browser, query);
  const page = await evalMain(browser, `window.fixtureOps.positionKnownAnchor(${JSON.stringify(item)},0.3)`);
  if (page?.status !== 'positioned') throw new Error(`anchor setup failed in ${query}: ${page?.status}`);
  await delay(100);
  const context = await newIsolatedContext(browser, frame.loaderId);
  const record = anchorRecord(await context.evalIn(`(${probeSource}).capture()`));
  return { context, record, frame };
}

async function run() {
  if (!fs.existsSync(edge)) throw new Error(`Edge executable not found: ${edge}`);
  const sessions = [];
  const first = await startBrowser('session-a', fixtureUrl('case=initial'));
  sessions.push(first);
  const initial = await newIsolatedContext(first);
  const positioned = await evalMain(first, `window.fixtureOps.positionKnownAnchor('item-040',0.3)`);
  if (positioned?.status !== 'positioned') throw new Error(`known synthetic anchor setup failed: ${positioned?.status}`);
  await delay(100);
  const captured = anchorRecord(await initial.evalIn(`(${probeSource}).capture()`));
  const anchorFile = path.join(outRoot, 'session-anchor.synthetic.json');
  fs.writeFileSync(anchorFile, `${JSON.stringify(captured, null, 2)}\n`, 'utf8');
  const firstFrame = initial.frame;
  const closeA = await closeBrowser(first);

  // Resume in a newly created browser/document and a fresh isolated execution
  // context. Only the minimal synthetic id and numeric fraction cross sessions.
  const saved = JSON.parse(fs.readFileSync(anchorFile, 'utf8'));
  const second = await startBrowser('session-b', fixtureUrl('case=resume'));
  sessions.push(second);
  const secondFrameBefore = await currentFrame(second);
  if (secondFrameBefore.loaderId === firstFrame.loaderId) throw new Error('document generation unexpectedly reused across browser sessions');
  await evalMain(second, 'window.fixtureOps.prepend(7)');
  const resumed = await newIsolatedContext(second, secondFrameBefore.loaderId);
  const restored = await resumed.evalIn(`(${probeSource}).restore(${JSON.stringify(saved)})`);
  const semanticMatch = restored.status === 'restored' && restored.id === saved.id;
  const nextOlder = await evalMain(second, `window.fixtureOps.nextSyntheticId('item-040')`);
  const scrolledOlder = await evalMain(second, `window.fixtureOps.scrollToNext('item-040')`);
  const geometryError = restored.errorViewportHeights;
  results.push({
    scenario: 'restart-and-insert-above',
    semanticMatch,
    savedSyntheticId: saved.id,
    restoredSyntheticId: restored.id ?? null,
    nextOlderSyntheticId: nextOlder,
    nextOlderCorrect: nextOlder === 'item-041' && scrolledOlder?.id === 'item-041' && scrolledOlder.visible === true,
    afterRestorationScroll: scrolledOlder,
    requestedViewportRatio: saved.viewportRatio,
    measuredErrorViewportHeights: geometryError ?? null,
    geometryWithinFivePercentOfViewport: Number.isFinite(geometryError) && geometryError <= 0.05,
    secondDocumentLoaderChanged: secondFrameBefore.loaderId !== firstFrame.loaderId,
    isolation: { pageGlobalInvisibleToProbe: resumed.probe.pageGlobalVisible === false, probeGlobalInvisibleToPage: true, hostInvokeAbsent: true },
    rootProcessExit: closeA.rootExitCode,
  });

  // The following checks use only synthetic items. Each navigated document
  // gets a new isolated context; prior-generation contexts are never reused.
  const reorderCase = await freshCapture(second, 'case=reorder');
  await evalMain(second, `window.fixtureOps.reorder('item-040')`);
  const reordered = await reorderCase.context.evalIn(`(${probeSource}).restore(${JSON.stringify(reorderCase.record)})`);
  results.push({ scenario: 'reordered-anchor', status: reordered.status, semanticMatch: reordered.id === reorderCase.record.id });

  const deleteCase = await freshCapture(second, 'case=deleted');
  await evalMain(second, `window.fixtureOps.deleteItem('item-040')`);
  const deleted = await deleteCase.context.evalIn(`(${probeSource}).restore(${JSON.stringify(deleteCase.record)})`);
  results.push({ scenario: 'deleted-anchor', status: deleted.status, safeFailure: deleted.status === 'anchor-not-currently-loaded' });

  const virtualCase = await freshCapture(second, 'case=virtualized');
  await evalMain(second, `window.fixtureOps.virtualize(1,20)`);
  const virtualized = await virtualCase.context.evalIn(`(${probeSource}).restore(${JSON.stringify(virtualCase.record)})`);
  results.push({ scenario: 'virtualized-anchor-absent', status: virtualized.status, safeFailure: virtualized.status === 'anchor-not-currently-loaded' });

  const nestedCase = await freshCapture(second, 'case=nested&nested=1');
  await evalMain(second, `window.fixtureOps.prepend(5)`);
  const nested = await nestedCase.context.evalIn(`(${probeSource}).restore(${JSON.stringify(nestedCase.record)})`);
  results.push({ scenario: 'nested-scroll-container', status: nested.status, container: nested.containerKind, semanticMatch: nested.id === nestedCase.record.id, geometryErrorViewportHeights: nested.errorViewportHeights ?? null });

  const delayedCase = await freshCapture(second, 'case=delayed');
  await evalMain(second, `window.fixtureOps.delayLayout()`);
  await delay(350);
  const delayed = await delayedCase.context.evalIn(`(${probeSource}).restore(${JSON.stringify(delayedCase.record)})`);
  results.push({ scenario: 'delayed-layout', status: delayed.status, semanticMatch: delayed.id === delayedCase.record.id, geometryErrorViewportHeights: delayed.errorViewportHeights ?? null });

  const incrementalCase = await freshCapture(second, 'case=incremental', 'item-040');
  await evalMain(second, `window.fixtureOps.virtualize(1,20)`);
  let incremental = await incrementalCase.context.evalIn(`(${probeSource}).restore(${JSON.stringify(incrementalCase.record)})`);
  let chunks = 0;
  while (incremental.status === 'anchor-not-currently-loaded' && chunks < limits.olderLoadChunks) {
    const start = chunks * 20 + 21;
    await evalMain(second, `window.fixtureOps.loadOlder(${start},20)`);
    chunks++;
    incremental = await incrementalCase.context.evalIn(`(${probeSource}).restore(${JSON.stringify(incrementalCase.record)})`);
  }
  results.push({ scenario: 'bounded-incremental-load', status: incremental.status, chunks, withinLimit: chunks <= limits.olderLoadChunks, semanticMatch: incremental.id === incrementalCase.record.id });

  const ambiguousCase = await freshCapture(second, 'case=ambiguous');
  await evalMain(second, `window.fixtureOps.duplicateItem('item-040')`);
  const ambiguous = await ambiguousCase.context.evalIn(`(${probeSource}).restore(${JSON.stringify(ambiguousCase.record)})`);
  results.push({ scenario: 'ambiguous-identifier', status: ambiguous.status, safeFailure: ambiguous.status === 'ambiguous-anchor' });

  const staleFrame = await currentFrame(second);
  const navLoader = staleFrame.loaderId;
  await navigateFixture(second, 'case=navigation-change');
  let staleRejected = false;
  try { await newIsolatedContext(second, navLoader); } catch (error) { staleRejected = /generation changed/.test(error.message); }
  results.push({ scenario: 'navigation-invalidates-prior-generation', staleRejected });

  const cancelCase = await freshCapture(second, 'case=user-cancel');
  const beforeCancel = await evalMain(second, `window.fixtureOps.positionKnownAnchor('item-010',0.3)`);
  const scrollBeforeCancel = await evalMain(second, 'document.scrollingElement.scrollTop');
  await evalMain(second, `document.dispatchEvent(new WheelEvent('wheel',{bubbles:true}))`);
  const cancelResult = await cancelCase.context.evalIn(`(${probeSource}).restore(${JSON.stringify(cancelCase.record)})`);
  const scrollAfterCancel = await evalMain(second, 'document.scrollingElement.scrollTop');
  results.push({ scenario: 'wheel-cancels-restoration', status: cancelResult.status, cancellationWorked: cancelResult.status === 'cancelled', scrollUnchanged: scrollBeforeCancel === scrollAfterCancel, fixturePositionSetup: beforeCancel?.status === 'positioned', note: 'synthetic local wheel event, not a physical mouse event' });
  await closeBrowser(second);

  const rejectedCount = validationFixtures.filter((record) => !validateAnchor(record).ok).length;
  results.push({ scenario: 'host-result-validation', rejectedCount, totalCases: validationFixtures.length, validRecordAccepted: validateAnchor(validFixtureRecord).ok, allRejected: rejectedCount === validationFixtures.length });

  const report = {
    package: 'F3.1C',
    engine: 'Edge headless Chromium only; not WebView2-specific evidence',
    edgePath: edge,
    fixtureOrigin: new URL(fixtureBase).origin,
    noRemoteNavigation: true,
    limits,
    scenarios: results,
    profiles: activeSessions.map((session) => ({ path: session.profilePath, cleaned: false, reason: 'retained until process-family cleanup can be verified' })),
  };
  fs.writeFileSync(path.join(outRoot, 'results.json'), `${JSON.stringify(report, null, 2)}\n`, 'utf8');
  process.stdout.write(`${JSON.stringify(report, null, 2)}\n`);
  if (!results[0]?.semanticMatch || !results[0]?.nextOlderCorrect) process.exitCode = 2;
}

if (process.argv.includes('--validate-only')) {
  const rejectedCount = validationFixtures.filter((record) => !validateAnchor(record).ok).length;
  const validation = {
    suite: 'F3.1C synthetic host record validation',
    validAccepted: validateAnchor(validFixtureRecord).ok,
    malformedRejected: rejectedCount === validationFixtures.length,
    rejectedCount,
    cases: validationFixtures.length,
  };
  process.stdout.write(`${JSON.stringify(validation, null, 2)}\n`);
  if (!validation.validAccepted || !validation.malformedRejected) process.exitCode = 2;
} else {
  run().catch(async (error) => {
    for (const session of activeSessions) {
      if (!session.closed) await closeBrowser(session).catch(() => {});
    }
    const summary = { package: 'F3.1C', status: 'INCONCLUSIVE', browser: edge, error: error.message, retainedProfiles: true };
    fs.writeFileSync(path.join(outRoot, 'launch-failure.json'), `${JSON.stringify(summary, null, 2)}\n`, 'utf8');
    process.stderr.write(`${JSON.stringify(summary, null, 2)}\n`);
    process.exitCode = 1;
  });
}
