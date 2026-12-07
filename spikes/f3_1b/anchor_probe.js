// F3.1B/C experiment only. Execute via CDP Runtime.evaluate in a
// Page.createIsolatedWorld context. Never evaluate this in production.
(() => {
  const LIMITS = Object.freeze({
    ancestorSteps: 32,
    hitTestOffsets: 5,
    nodesScanned: 20_000,
    articlesScanned: 500,
    idChars: 2048,
    ratioMin: 0,
    ratioMax: 1,
  });
  const isolatedMarker = 'polydeck-f3-1c-isolated-world';
  globalThis.__f31cProbeMarker = isolatedMarker;
  if (!globalThis.__f31cCancelToken) {
    globalThis.__f31cCancelToken = { cancelled: false };
    for (const eventName of ['wheel', 'pointerdown', 'keydown', 'touchstart']) {
      document.addEventListener(eventName, () => { globalThis.__f31cCancelToken.cancelled = true; }, { capture: true, once: true });
    }
  }

  const validItemUrl = (value) => {
    if (typeof value !== 'string' || value.length === 0 || value.length > LIMITS.idChars) return false;
    try {
      const url = new URL(value, location.href);
      return url.protocol === 'https:' && url.origin === 'https://fixture.invalid'
        && !url.username && !url.password && url.pathname.startsWith('/posts/');
    } catch {
      return false;
    }
  };

  const allowedFixtureDocument = () =>
    location.pathname.endsWith('/feed.html')
    && ((location.protocol === 'file:')
      || (location.protocol === 'https:' && location.host === 'tauri.localhost'));

  const scrollContainerFor = (item) => {
    let node = item.parentElement;
    for (let steps = 0; node && node !== document.body && steps < LIMITS.ancestorSteps; steps++, node = node.parentElement) {
      const style = getComputedStyle(node);
      if (/(auto|scroll)/.test(style.overflowY) && node.scrollHeight > node.clientHeight + 1) return node;
    }
    return document.scrollingElement || document.documentElement;
  };

  const viewportFor = (container) => {
    if (container === document.scrollingElement || container === document.documentElement || container === document.body) {
      return { top: 0, height: window.innerHeight, kind: 'document' };
    }
    const rect = container.getBoundingClientRect();
    return { top: rect.top + container.clientTop, height: container.clientHeight, kind: 'nested' };
  };

  const articleFromPoint = (x, y) => {
    for (let offset = 0; offset < LIMITS.hitTestOffsets; offset++) {
      const pointY = Math.min(window.innerHeight - 1, y + offset * 8);
      const stack = document.elementsFromPoint(x, pointY);
      for (const hit of stack) {
        let node = hit;
        for (let depth = 0; node && depth < LIMITS.ancestorSteps; depth++, node = node.parentElement) {
          if (node.tagName === 'ARTICLE') return node;
        }
      }
    }
    return null;
  };

  const bookmarkInArticle = (article, exactHref = undefined) => {
    const walker = document.createTreeWalker(article, NodeFilter.SHOW_ELEMENT);
    let visited = 0;
    let found = null;
    while (walker.nextNode()) {
      if (++visited > 256) return { status: 'item-scan-limit' };
      const node = walker.currentNode;
      if (node.tagName !== 'A' || !node.relList.contains('bookmark')) continue;
      const href = node.href;
      if (!validItemUrl(href)) continue;
      if (exactHref === undefined || href === exactHref) {
        if (found) return { status: 'ambiguous-anchor' };
        found = { element: node, href };
      }
    }
    return found ? { status: 'found', ...found } : { status: 'anchor-not-found' };
  };

  const capture = () => {
    if (!allowedFixtureDocument()) return { status: 'wrong-document' };
    const y = Math.round(window.innerHeight * 0.3);
    const article = articleFromPoint(Math.round(window.innerWidth * 0.5), y);
    if (!article) return { status: 'no-item-at-reading-line' };
    const bookmark = bookmarkInArticle(article);
    if (bookmark.status !== 'found') return { status: bookmark.status };
    const container = scrollContainerFor(article);
    const viewport = viewportFor(container);
    if (!Number.isFinite(viewport.height) || viewport.height <= 0) return { status: 'invalid-viewport' };
    const rect = article.getBoundingClientRect();
    const ratio = (rect.top - viewport.top) / viewport.height;
    if (!Number.isFinite(ratio)) return { status: 'invalid-geometry' };
    return {
      status: 'captured',
      id: bookmark.href,
      viewportRatio: Math.max(LIMITS.ratioMin, Math.min(LIMITS.ratioMax, ratio)),
      containerKind: viewport.kind,
      probeLimits: LIMITS,
    };
  };

  const restore = async (record) => {
    if (globalThis.__f31cCancelToken.cancelled) return { status: 'cancelled' };
    if (!record || typeof record !== 'object' || !validItemUrl(record.id)
      || !Number.isFinite(record.viewportRatio)
      || record.viewportRatio < LIMITS.ratioMin || record.viewportRatio > LIMITS.ratioMax) {
      return { status: 'invalid-record' };
    }
    if (!allowedFixtureDocument()) return { status: 'wrong-document' };
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_ELEMENT);
    let nodes = 0;
    let articles = 0;
    let foundArticle = null;
    let anchorCount = 0;
    while (walker.nextNode()) {
      if (++nodes > LIMITS.nodesScanned) return { status: 'document-scan-limit' };
      const node = walker.currentNode;
      if (node.tagName === 'ARTICLE') {
        if (++articles > LIMITS.articlesScanned) return { status: 'article-scan-limit' };
        const result = bookmarkInArticle(node, record.id);
        if (result.status === 'item-scan-limit') return { status: result.status };
        if (result.status === 'ambiguous-anchor') return { status: result.status };
        if (result.status === 'found') {
          anchorCount++;
          foundArticle = node;
          if (anchorCount > 1) return { status: 'ambiguous-anchor' };
        }
      }
    }
    if (!foundArticle) return { status: 'anchor-not-currently-loaded' };

    const container = scrollContainerFor(foundArticle);
    const viewport = viewportFor(container);
    if (!Number.isFinite(viewport.height) || viewport.height <= 0) return { status: 'invalid-viewport' };
    const requestedTop = viewport.top + record.viewportRatio * viewport.height;
    const before = foundArticle.getBoundingClientRect().top;
    if (globalThis.__f31cCancelToken.cancelled) return { status: 'cancelled' };
    container.scrollTop += before - requestedTop;
    await new Promise((resolve) => requestAnimationFrame(resolve));
    const after = foundArticle.getBoundingClientRect().top;
    const ratio = (after - viewport.top) / viewport.height;
    return {
      status: 'restored',
      id: record.id,
      actualViewportRatio: Number.isFinite(ratio) ? Math.max(0, Math.min(1, ratio)) : null,
      errorViewportHeights: Number.isFinite(ratio) ? Math.abs(ratio - record.viewportRatio) : null,
      containerKind: viewport.kind,
    };
  };

  return {
    protocol: location.protocol,
    pageGlobalVisible: typeof window.fixturePageMarker !== 'undefined',
    isolatedMarker,
    capture,
    restore,
    limits: LIMITS,
  };
})()
