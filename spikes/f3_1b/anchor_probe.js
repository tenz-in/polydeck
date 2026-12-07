// F3.1B experiment only. Execute with CDP Runtime.evaluate in a named
// Page.createIsolatedWorld context. No IPC, body text, titles or author data.
(() => {
  const worldMarker = 'polydeck-f3-1b-isolated-world';
  globalThis.__polydeckF31BMarker = worldMarker;

  const scrollContainerFor = (element) => {
    for (let node = element.parentElement; node && node !== document.body; node = node.parentElement) {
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

  const visibleArticles = () => [...document.querySelectorAll('article')]
    .map((article) => ({ article, link: article.querySelector('a[rel="bookmark"][href]') }))
    .filter((item) => item.link);

  const capture = () => {
    const items = visibleArticles();
    if (items.length === 0) return { status: 'no-semantic-candidate' };
    const container = scrollContainerFor(items[0].article);
    const viewport = viewportFor(container);
    const line = viewport.top + Math.max(1, viewport.height * 0.3);
    const candidates = items.map((item) => {
      const rect = item.article.getBoundingClientRect();
      return { ...item, rect, distance: rect.bottom < line ? line - rect.bottom : rect.top > line ? rect.top - line : 0 };
    }).filter((item) => item.rect.bottom > viewport.top && item.rect.top < viewport.top + viewport.height)
      .sort((a, b) => a.distance - b.distance || a.rect.top - b.rect.top);
    const found = candidates[0];
    if (!found) return { status: 'no-visible-candidate' };
    const ratio = Math.max(0, Math.min(1, (found.rect.top - viewport.top) / viewport.height));
    return {
      status: 'captured',
      permalink: found.link.href,
      viewportRatio: ratio,
      containerKind: viewport.kind,
    };
  };

  const restore = async (saved) => {
    if (!saved || typeof saved.permalink !== 'string' || !Number.isFinite(saved.viewportRatio)) {
      return { status: 'invalid-record' };
    }
    const links = [...document.querySelectorAll('a[rel="bookmark"][href]')]
      .filter((link) => link.href === saved.permalink);
    if (links.length !== 1) return { status: links.length ? 'ambiguous-anchor' : 'anchor-not-currently-loaded' };

    const article = links[0].closest('article');
    if (!article) return { status: 'anchor-container-missing' };
    const container = scrollContainerFor(article);
    const viewport = viewportFor(container);
    const wantedTop = viewport.top + saved.viewportRatio * viewport.height;
    const before = article.getBoundingClientRect().top;
    container.scrollTop += before - wantedTop;
    await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    const after = article.getBoundingClientRect().top;
    return {
      status: 'restored',
      permalink: links[0].href,
      containerKind: viewport.kind,
      requestedRatio: saved.viewportRatio,
      actualRatio: Math.max(0, Math.min(1, (after - viewport.top) / viewport.height)),
      errorViewportHeights: Math.abs(after - wantedTop) / viewport.height,
    };
  };

  return {
    origin: location.origin,
    protocol: location.protocol,
    pageMarkerVisible: typeof window.fixturePageMarker !== 'undefined',
    worldMarker,
    capture,
    restore,
  };
})()
