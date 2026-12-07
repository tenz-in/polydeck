(() => {
  'use strict';
  const count = Math.max(4, Math.min(8, Number(window.PROBE_VIEW_COUNT) || 8));
  const widths = [420, 560, 380, 500, 450, 600, 360, 520].slice(0, count);
  const extent = widths.reduce((a, b) => a + b, 0);
  const headers = document.getElementById('columns');
  const slider = document.getElementById('scroll');
  const status = document.getElementById('status');
  let viewportWidth = document.documentElement.clientWidth;
  let state = { offset: 0, selected: 0 };

  widths.forEach((width, index) => {
    const header = document.createElement('div');
    header.className = 'column-header';
    header.dataset.index = String(index);
    header.innerHTML = `<span class="grip" aria-hidden="true">⠿</span><button type="button" aria-label="Select column ${index + 1}">Fixture column ${index + 1}</button>`;
    header.querySelector('button').addEventListener('click', () => select(index));
    headers.appendChild(header);
  });

  function route(offset, selected, action) {
    const safeOffset = Math.max(0, Math.min(Math.round(offset), Math.ceil(extent)));
    const safeSelected = Math.max(0, Math.min(count - 1, Math.trunc(selected)));
    window.location.href = `https://tauri.localhost/probe-control?offset=${safeOffset}&selected=${safeSelected}&action=${action}`;
  }
  function select(index) {
    index = Math.max(0, Math.min(count - 1, index));
    let offset = state.offset;
    let start = widths.slice(0, index).reduce((a, b) => a + b, 0);
    let end = start + widths[index];
    if (start < offset) offset = start;
    if (end > offset + viewportWidth) offset = end - viewportWidth;
    route(offset, index, 'select');
  }
  document.getElementById('previous').addEventListener('click', () => select(state.selected - 1));
  document.getElementById('next').addEventListener('click', () => select(state.selected + 1));
  slider.addEventListener('input', () => route(Number(slider.value), state.selected, 'scroll'));
  document.addEventListener('keydown', event => {
    if (!event.altKey) return;
    if (event.key === 'ArrowLeft') { event.preventDefault(); select(state.selected - 1); }
    if (event.key === 'ArrowRight') { event.preventDefault(); select(state.selected + 1); }
  });

  window.setViewport = (offset, selected, width, total) => {
    if (![offset, selected, width, total].every(Number.isFinite)) return;
    state = { offset: Math.max(0, offset), selected: Math.max(0, Math.min(count - 1, selected)) };
    viewportWidth = Math.max(1, width);
    slider.max = String(Math.max(0, Math.round(total - width)));
    slider.value = String(Math.min(Number(slider.max), Math.round(state.offset)));
    document.getElementById('view-count').textContent = `${count} native views`;
    document.getElementById('range-label').textContent = `${Math.round(state.offset)} / ${Math.round(Number(slider.max))} px`;
    status.textContent = `Selected ${state.selected + 1} of ${count}`;
    let left = 0;
    for (const header of headers.children) {
      const index = Number(header.dataset.index);
      header.style.left = `${left - state.offset}px`;
      header.style.width = `${widths[index]}px`;
      header.setAttribute('aria-current', index === state.selected ? 'true' : 'false');
      left += widths[index];
    }
  };
  window.setViewport(0, 0, viewportWidth, extent);
  new ResizeObserver(() => window.setViewport(state.offset, state.selected, document.documentElement.clientWidth, extent)).observe(document.documentElement);
})();
