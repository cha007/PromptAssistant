const invoke = (cmd, args = {}) => window.__TAURI_INTERNALS__.invoke(cmd, args);
const rect = document.getElementById('rect');
const hint = document.getElementById('hint');

let start = null;

window.addEventListener('pointerdown', (e) => {
  if (e.button !== 0) return;
  start = { x: e.clientX, y: e.clientY };
  rect.hidden = false;
  rect.style.left = `${start.x}px`;
  rect.style.top = `${start.y}px`;
  rect.style.width = '0px';
  rect.style.height = '0px';
  hint.hidden = true;
});

window.addEventListener('pointermove', (e) => {
  if (!start) return;
  rect.style.left = `${Math.min(start.x, e.clientX)}px`;
  rect.style.top = `${Math.min(start.y, e.clientY)}px`;
  rect.style.width = `${Math.abs(e.clientX - start.x)}px`;
  rect.style.height = `${Math.abs(e.clientY - start.y)}px`;
});

window.addEventListener('pointerup', async () => {
  if (!start) return;
  start = null;
  const left = Math.round(parseFloat(rect.style.left));
  const top = Math.round(parseFloat(rect.style.top));
  const width = Math.round(parseFloat(rect.style.width));
  const height = Math.round(parseFloat(rect.style.height));
  if (width < 4 || height < 4) { await cancel(); return; }
  try {
    await invoke('capture_region', {
      x: left, y: top, width, height,
      scale: window.devicePixelRatio || 1,
    });
  } catch (err) {
    await invoke('close_capture');
    alert('截图失败：' + err);
  }
});

window.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') cancel();
});

async function cancel() {
  start = null;
  await invoke('close_capture');
}
