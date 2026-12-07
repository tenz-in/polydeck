// Standalone Chromium/WebView2-engine feasibility experiment. All navigation
// is to a local fixture, with an isolated temporary Edge profile and loopback
// DevTools endpoint. This is not a Polydeck integration harness.
import fs from 'node:fs';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, '..', '..');
const targetRoot = path.join(repo, 'target', 'f3_1b');
const fixture = pathToFileURL(path.join(here, 'fixtures', 'feed.html')).href;
const edge = process.env.POLYDECK_F3_EDGE || 'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe';
const probeSource = fs.readFileSync(path.join(here, 'anchor_probe.js'), 'utf8');
const scenarios = ['insert-above', 'reorder', 'delete', 'virtualize', 'incremental-load', 'late-layout', 'nested'];
const samples = [];

fs.mkdirSync(targetRoot, { recursive: true });

function delay(ms) { return new Promise((resolve) => setTimeout(resolve, ms)); }

async function waitForExit(child, timeoutMs) {
  if (child.exitCode !== null) return true;
  return Promise.race([
    new Promise((resolve) => child.once('exit', () => resolve(true))),
    delay(timeoutMs).then(() => false),
  ]);
}

async function waitForFile(file, child, deadline, getOutput) {
  while (Date.now() < deadline) {
    if (child.exitCode !== null) throw new Error(`Edge exited before DevTools startup (code ${child.exitCode}): ${getOutput()}`);
    if (fs.existsSync(file)) return;
    await delay(50);
  }
  throw new Error('Timed out waiting for isolated Edge DevTools port.');
}

async function runScenario(name) {
  const profile = fs.mkdtempSync(path.join(targetRoot, `${name}-profile-`));
  const canonicalRoot = fs.realpathSync(targetRoot);
  const canonicalProfile = fs.realpathSync(profile);
  if (!canonicalProfile.startsWith(canonicalRoot + path.sep)) throw new Error('Refusing profile path outside isolated target root.');
  const activePortFile = path.join(profile, 'DevToolsActivePort');
  const args = [
    '--headless=new', '--disable-gpu', '--no-first-run', '--no-default-browser-check',
    '--disable-extensions', '--disable-background-networking', '--disable-component-update',
    '--remote-debugging-address=127.0.0.1', '--remote-debugging-port=0',
    `--user-data-dir=${profile}`, '--window-size=1000,760',
    `${fixture}?case=${encodeURIComponent(name)}${name === 'nested' ? '&nested=1' : ''}`,
  ];
  const child = spawn(edge, args, { stdio: ['ignore', 'pipe', 'pipe'], windowsHide: true });
  let launchOutput = '';
  child.stdout.on('data', (chunk) => { launchOutput = (launchOutput + chunk.toString()).slice(-4000); });
  child.stderr.on('data', (chunk) => { launchOutput = (launchOutput + chunk.toString()).slice(-4000); });
  let pageSocket;
  let browserSocket;
  try {
    await waitForFile(activePortFile, child, Date.now() + 12000, () => launchOutput);
    const [portLine, browserPath] = fs.readFileSync(activePortFile, 'utf8').trim().split(/\r?\n/);
    const port = Number(portLine);
    if (!Number.isInteger(port) || port < 1 || port > 65535) throw new Error('Invalid loopback DevTools port.');
    const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const page = targets.find((entry) => entry.type === 'page' && entry.url.startsWith(fixture));
    if (!page?.webSocketDebuggerUrl) throw new Error('Fixture page CDP endpoint unavailable.');
    const connect = async (endpoint) => {
      const socket = new WebSocket(endpoint);
      await new Promise((resolve, reject) => {
        socket.addEventListener('open', resolve, { once: true });
        socket.addEventListener('error', () => reject(new Error('Could not connect to local fixture CDP endpoint.')), { once: true });
        setTimeout(() => reject(new Error('Timed out connecting to local fixture CDP endpoint.')), 5000).unref();
      });
      let nextId = 0;
      const pending = new Map();
      socket.addEventListener('message', (event) => {
        const message = JSON.parse(event.data);
        if (!message.id || !pending.has(message.id)) return;
        const { resolve, reject } = pending.get(message.id);
        pending.delete(message.id);
        if (message.error) reject(new Error(message.error.message || 'CDP call failed'));
        else resolve(message.result || {});
      });
      const call = (method, params = {}) => new Promise((resolve, reject) => {
        const id = ++nextId;
        pending.set(id, { resolve, reject });
        socket.send(JSON.stringify({ id, method, params }));
        setTimeout(() => {
          if (pending.delete(id)) reject(new Error(`CDP timeout: ${method}`));
        }, 5000).unref();
      });
      return { socket, call };
    };
    const pageCdp = await connect(page.webSocketDebuggerUrl);
    pageSocket = pageCdp.socket;
    const browserEndpoint = `ws://127.0.0.1:${port}${browserPath}`;
    const browserCdp = await connect(browserEndpoint);
    browserSocket = browserCdp.socket;
    const call = pageCdp.call;
    await call('Page.enable');
    await call('Runtime.enable');
    await delay(350);
    const tree = await call('Page.getFrameTree');
    const frameId = tree.frameTree.frame.id;
    const isolated = await call('Page.createIsolatedWorld', { frameId, worldName: 'PolydeckReadAnchorProbe', grantUniveralAccess: false });
    const contextId = isolated.executionContextId;
    const evalIn = async (expression, targetContext) => {
      const result = await call('Runtime.evaluate', {
        expression, contextId: targetContext, awaitPromise: true, returnByValue: true,
        userGesture: false, includeCommandLineAPI: false,
      });
      if (result.exceptionDetails) throw new Error(`Fixture evaluation failed: ${result.exceptionDetails.text || 'exception'}`);
      return result.result?.value;
    };
    const probe = await evalIn(`(${probeSource})`, contextId);
    if (!probe || probe.protocol !== 'file:' || probe.pageMarkerVisible !== false) {
      throw new Error('Isolated execution-context assertion failed.');
    }

    const nestedSetup = name === 'nested'
      ? `document.querySelector('#inner').scrollTop=2600`
      : `window.scrollTo(0,${name === 'incremental-load' ? 9600 : 5200})`;
    await evalIn(`(()=>{${nestedSetup};return true})()`, undefined);
    await delay(100);
    const saved = await evalIn(`(${probeSource}).capture()`, contextId);
    if (saved?.status !== 'captured') throw new Error(`Anchor capture failed for ${name}: ${saved?.status}`);

    const mutation = {
      'insert-above': `window.fixtureOps.prepend(7)`,
      reorder: `window.fixtureOps.reorder(${JSON.stringify(saved.permalink.split('/').at(-1))})`,
      delete: `window.fixtureOps.deleteItem(${JSON.stringify(saved.permalink.split('/').at(-1))})`,
      virtualize: `window.fixtureOps.virtualize(1,20)`,
      'incremental-load': `window.fixtureOps.virtualize(1,20)`,
      'late-layout': `window.fixtureOps.delayLayout()`,
      nested: `window.fixtureOps.prepend(5)`,
    }[name];
    await evalIn(`(()=>{${mutation};return true})()`, undefined);
    if (name === 'late-layout') await delay(350);
    let restored = await evalIn(`(${probeSource}).restore(${JSON.stringify(saved)})`, contextId);
    let incrementalAttempts = 0;
    if (name === 'incremental-load' && restored.status === 'anchor-not-currently-loaded') {
      await evalIn('window.fixtureOps.loadOlder(21,30)', undefined);
      incrementalAttempts++;
      restored = await evalIn(`(${probeSource}).restore(${JSON.stringify(saved)})`, contextId);
      if (restored.status === 'anchor-not-currently-loaded') {
        await evalIn('window.fixtureOps.loadOlder(51,30)', undefined);
        incrementalAttempts++;
        restored = await evalIn(`(${probeSource}).restore(${JSON.stringify(saved)})`, contextId);
      }
    }
    const worldCheck = await evalIn(`({pageMarkerVisible:typeof window.fixturePageMarker!=='undefined', marker:window.__polydeckF31BMarker, origin:location.origin})`, contextId);
    const pageWorldCheck = await evalIn(`({isolatedMarker:typeof window.__polydeckF31BMarker, pageMarker:window.fixturePageMarker})`, undefined);
    samples.push({
      scenario: name,
      isolatedWorldGlobals: worldCheck.pageMarkerVisible === false && pageWorldCheck.isolatedMarker === 'undefined',
      documentOrigin: worldCheck.origin,
      capturedFixturePermalink: saved.permalink,
      capturedViewportRatio: saved.viewportRatio,
      containerKind: saved.containerKind,
      restore: restored,
      incrementalAttempts,
      pageCanReadIsolatedMarker: pageWorldCheck.isolatedMarker !== 'undefined',
    });
    await browserCdp.call('Browser.close').catch(() => {});
    const exited = await waitForExit(child, 5000);
    if (!exited && child.exitCode === null) throw new Error(`Edge child did not exit naturally for ${name}; profile retained at disposable path.`);
    if (child.exitCode === null) throw new Error(`Edge child did not exit for ${name}; profile retained at disposable path.`);
    pageSocket.close();
    browserSocket.close();
    pageSocket = undefined;
    browserSocket = undefined;
    const finalProfile = fs.realpathSync(profile);
    if (finalProfile.startsWith(canonicalRoot + path.sep)) fs.rmSync(finalProfile, { recursive: true, force: true });
  } catch (error) {
    try { browserSocket?.send(JSON.stringify({ id: 999999, method: 'Browser.close', params: {} })); } catch {}
    try { pageSocket?.close(); } catch {}
    try { browserSocket?.close(); } catch {}
    if (child.exitCode === null) {
      const exited = await waitForExit(child, 5000);
      if (!exited && child.exitCode === null) throw new Error(`${name}: test failed and Edge did not exit after Browser.close; profile retained at ${profile}; original: ${error.message}`);
    }
    // Keep failed profile for diagnosis, still isolated beneath target/f3_1b.
    throw new Error(`${name}: ${error.message}; disposable profile retained at ${profile}`);
  }
}

for (const scenario of scenarios) await runScenario(scenario);
const report = {
  suite: 'F3.1B semantic anchor fixture probe',
  environment: { browser: 'Microsoft Edge headless, isolated user-data-dir', network: 'disabled/background networking disabled; file fixture only' },
  scenarios: samples,
};
fs.mkdirSync(path.join(repo, 'docs', 'evidence', 'f3'), { recursive: true });
fs.writeFileSync(path.join(repo, 'docs', 'evidence', 'f3', 'F3_1B_FIXTURE_RESULTS.json'), `${JSON.stringify(report, null, 2)}\n`, 'utf8');
process.stdout.write(`${JSON.stringify(report, null, 2)}\n`);
