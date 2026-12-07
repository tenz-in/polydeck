(() => {
  const id = Number(window.PROBE_COLUMN_ID) || 0;
  document.getElementById('column').textContent = `Column ${id}`;
  let count = 0;
  document.getElementById('increment').addEventListener('click', () => { count += 1; document.getElementById('counter').textContent = String(count); });
  const main = document.getElementById('items');
  for (let i = 1; i <= 24; i += 1) {
    const article = document.createElement('article');
    article.className = 'item';
    article.innerHTML = `<b>Synthetic fixture item ${String(i).padStart(3, '0')}</b><small>Local content only · view state ${id}</small>`;
    main.appendChild(article);
  }
})();
