const invoke = (cmd, args = {}) => window.__TAURI_INTERNALS__.invoke(cmd, args);
const $ = (id) => document.getElementById(id);

const GROUPS = [
  { id: 'mode', label: '模式', icon: '◈', avatar: '🧩', categories: ['效率工具', '写作润色'] },
  { id: 'expert', label: '专家', icon: '✦', avatar: '👤', categories: ['角色设定'] },
  { id: 'skill', label: '技能', icon: '⚡', avatar: '🛠️', categories: ['编程开发'] },
  { id: 'screenshot', label: '截图', icon: '📷', avatar: '📷', categories: [] },
];

const SWATCHES = ['#4f7cff', '#8b6cff', '#00a991', '#ff7a59', '#e0538a', '#2c3e50'];
const BAR_WIDTH = 326;

const state = {
  templates: [],
  activeGroup: 'expert',
  query: '',
  view: 'bar',
  editing: false,
  settingsBackGroup: null,
  current: null,
  settings: { color: '#4f7cff', opacity: 0.96, bar_width: 460 },
  lastWindowSize: '',
  ready: false,
};

let menuHoverTimer = null;
let closeTimer = null;
let toastTimer = null;
let pendingFill = null;

function escapeHtml(value) {
  return String(value ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

function toast(message) {
  const el = $('toast');
  el.textContent = message;
  el.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { el.hidden = true; }, 1800);
}

let confirmResolve = null;

function askConfirm(message) {
  return new Promise((resolve) => {
    confirmResolve = resolve;
    $('confirmText').textContent = message;
    $('confirmModal').hidden = false;
  });
}

function closeConfirm(result) {
  if (!confirmResolve) return;
  $('confirmModal').hidden = true;
  const resolve = confirmResolve;
  confirmResolve = null;
  resolve(result);
}

function hexToRgb(hex) {
  const m = String(hex || '').trim().replace('#', '');
  const full = m.length === 3 ? m.split('').map((c) => c + c).join('') : m;
  const n = parseInt(full, 16);
  if (Number.isNaN(n)) return [79, 124, 255];
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function renderSwatches() {
  $('colorSwatches').innerHTML = SWATCHES.map(
    (c) => `<button class="swatch" data-color="${c}" style="background:${c}" title="${c}"></button>`
  ).join('');
}

function applyTheme() {
  const [r, g, b] = hexToRgb(state.settings.color);
  const bg = [r, g, b].map((v) => Math.round(v * 0.08 + 255 * 0.92));
  const root = document.documentElement.style;
  root.setProperty('--accent', state.settings.color);
  root.setProperty('--accent-rgb', `${r}, ${g}, ${b}`);
  root.setProperty('--bg-rgb', bg.join(', '));
  root.setProperty('--window-alpha', String(state.settings.opacity));
  $('opacityValue').textContent = `${Math.round(state.settings.opacity * 100)}%`;
  $('opacityRange').value = Math.round(state.settings.opacity * 100);
  $('colorPicker').value = state.settings.color;
  document.querySelectorAll('.swatch').forEach((el) => {
    el.classList.toggle('selected', el.dataset.color.toLowerCase() === state.settings.color.toLowerCase());
  });
}

async function persistSettings() {
  try {
    await invoke('save_settings', { settings: state.settings });
  } catch (err) {
    toast('设置保存失败：' + err);
  }
}

function resize(height) {
  const width = BAR_WIDTH;
  const key = `${width}x${height}`;
  if (key === state.lastWindowSize) return;
  state.lastWindowSize = key;
  invoke('set_window_size', { width, height });
}

function setView(view) {
  clearTimeout(menuHoverTimer);
  clearTimeout(closeTimer);
  state.view = view;
  $('popup').hidden = view === 'bar';
  $('settingsView').hidden = view !== 'settings';
  $('listPanel').hidden = view === 'settings' || state.editing;
  $('editView').hidden = !state.editing;
  if (view === 'bar') resize(44);
  else if (view === 'settings') resize(380);
  else resize(420);
}

function activeGroup() {
  return GROUPS.find((g) => g.id === state.activeGroup) || GROUPS[0];
}

function renderMenu() {
  $('menuItems').innerHTML = GROUPS.map((g) => `
    <button class="menu-item ${g.id === state.activeGroup ? 'active' : ''}" data-group="${g.id}" title="${g.label}">
      <span class="menu-icon">${g.icon}</span><span>${g.label}</span>
    </button>`).join('');
}

async function triggerScreenshot() {
  clearTimeout(menuHoverTimer);
  setView('bar');
  try {
    await invoke('open_screenshot');
  } catch (err) {
    toast('截图失败：' + err);
  }
}

function openPopup(group) {
  if (group === 'screenshot') { triggerScreenshot(); return; }
  state.activeGroup = group;
  state.query = '';
  $('searchInput').value = '';
  setEditing(false);
  setView('popup');
  renderMenu();
  requestAnimationFrame(renderList);
}

async function closePopup() {
  if (state.view !== 'popup') return;
  if (state.editing && !(await askConfirm('有未保存的修改，确定关闭吗？'))) return;
  setEditing(false);
  setView('bar');
}

async function openSettings() {
  if (state.editing && !(await askConfirm('有未保存的修改，确定去设置吗？'))) return;
  state.settingsBackGroup = state.view === 'popup' ? state.activeGroup : null;
  setEditing(false);
  setView('settings');
}

function closeSettings() {
  if (state.settingsBackGroup) openPopup(state.settingsBackGroup);
  else setView('bar');
  state.settingsBackGroup = null;
}

function isSubsequence(needle, haystack) {
  let i = 0;
  for (const ch of haystack) {
    if (ch === needle[i]) i++;
    if (i === needle.length) return true;
  }
  return needle.length === 0;
}

function levenshtein(a, b) {
  if (a === b) return 0;
  if (!a.length) return b.length;
  if (!b.length) return a.length;
  let prev = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i++) {
    const curr = [i];
    for (let j = 1; j <= b.length; j++) {
      curr[j] = Math.min(prev[j] + 1, curr[j - 1] + 1, prev[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
    }
    prev = curr;
  }
  return prev[b.length];
}

function fuzzyMatch(text, query) {
  const q = String(query || '').trim().toLowerCase();
  if (!q) return true;
  const t = String(text || '').toLowerCase();
  if (t.includes(q)) return true;
  const words = t.split(/[\s,，。、/\-_]+/).filter(Boolean);
  return q.split(/\s+/).every((token) =>
    t.includes(token) ||
    isSubsequence(token, t) ||
    words.some((word) => levenshtein(token, word) <= (token.length >= 5 ? 2 : 1))
  );
}

function visibleTemplates() {
  const group = activeGroup();
  const q = state.query.trim().toLowerCase();
  return state.templates.filter((t) => {
    if (!group.categories.includes(t.category)) return false;
    if (!q) return true;
    const metaText = [t.title, t.description, t.tags.join(' ')].join(' ');
    if (metaText.toLowerCase().includes(q)) return true;
    if (String(t.body || '').toLowerCase().includes(q)) return true;
    return fuzzyMatch(metaText, q);
  });
}

function renderList() {
  const group = activeGroup();
  $('moreBtn').textContent = `＋ 新建${group.label}`;
  const items = visibleTemplates();
  if (!items.length) {
    $('templateList').innerHTML = `<div class="empty">暂无${group.label}模板<br>点击下方按钮新建</div>`;
    return;
  }
  $('templateList').innerHTML = items.map((t) => `
    <div class="tpl-item" data-id="${escapeHtml(t.id)}">
      <div class="avatar" title="拖动排序">${group.avatar}</div>
      <div class="tpl-main">
        <div class="tpl-title">${escapeHtml(t.title)}</div>
        <div class="tpl-desc">${escapeHtml(t.description || t.tags.join(' · ') || t.category)}</div>
      </div>
      <button class="tpl-edit" data-act="edit" title="编辑">✎</button>
    </div>`).join('');
}

function setEditing(editing) {
  state.editing = editing;
  $('editView').hidden = !editing;
  $('listPanel').hidden = editing;
  if (!editing) $('templateList').scrollTop = 0;
}

function openEdit(template) {
  state.current = template;
  $('editTitle').value = template.title;
  $('editCategory').value = template.category;
  $('editTags').value = template.tags.join(', ');
  $('editHotkey').value = template.hotkey || '';
  $('editBody').value = template.body;
  setEditing(true);
  $('editTitle').focus();
  $('editTitle').select();
}

async function refresh() {
  state.templates = await invoke('list_templates');
  renderMenu();
  renderList();
}

async function copyTemplate(template, paste) {
  if (!template) { toast('请先选择一个模板'); return; }
  try {
    await invoke('copy_text', { text: template.body, paste, title: template.title });
    state.current = template;
    if (!paste) toast('已复制，按 Ctrl+V 粘贴');
  } catch (err) {
    toast('复制失败：' + err);
  }
}

function extractVariables(text) {
  const names = [];
  const re = /\{\{([^{}]+)\}\}|\{\?([^{}]+)\}/g;
  let match;
  while ((match = re.exec(String(text || ''))) !== null) {
    const name = (match[1] || match[2]).trim();
    if (name && !names.includes(name)) names.push(name);
  }
  return names;
}

function closeFill() {
  pendingFill = null;
  $('fillModal').hidden = true;
}

function askFill(template, paste) {
  if (!template) { toast('请先选择一个模板'); return; }
  const names = extractVariables(template.body);
  if (!names.length) { copyTemplate(template, paste); return; }
  pendingFill = { template, paste };
  $('fillFields').innerHTML = names.map((name) => `
    <label class="fill-field">
      <span>${escapeHtml(name)}</span>
      <input data-var="${escapeHtml(name)}" placeholder="输入 ${escapeHtml(name)}">
    </label>`).join('');
  $('fillModal').hidden = false;
  const first = $('fillFields').querySelector('input');
  if (first) first.focus();
}

async function confirmFill() {
  if (!pendingFill) return;
  const { template, paste } = pendingFill;
  let text = template.body;
  $('fillFields').querySelectorAll('input').forEach((input) => {
    const name = input.dataset.var;
    const value = input.value.trim() || name;
    text = text.split(`{{${name}}}`).join(value).split(`{?${name}}`).join(value);
  });
  closeFill();
  await copyTemplate({ ...template, body: text }, paste);
}

async function saveEdit() {
  if (!state.current) return;
  const meta = {
    title: $('editTitle').value.trim() || '未命名模板',
    category: $('editCategory').value.trim() || '未分类',
    tags: $('editTags').value.split(/[,，]/).map((s) => s.trim()).filter(Boolean),
    description: state.current.description || '',
    updated: state.current.updated || '',
    hotkey: $('editHotkey').value.trim(),
  };
  try {
    const saved = await invoke('save_template', { id: state.current.id, meta, body: $('editBody').value });
    state.current = saved;
    setEditing(false);
    await refresh();
    await invoke('reload_hotkeys');
    toast('已保存');
  } catch (err) {
    toast('保存失败：' + err);
  }
}

async function deleteEdit() {
  if (!state.current) return;
  if (!(await askConfirm(`确定删除「${state.current.title}」吗？`))) return;
  try {
    await invoke('delete_template', { id: state.current.id });
    setEditing(false);
    await refresh();
    await invoke('reload_hotkeys');
    toast('已删除');
  } catch (err) {
    toast('删除失败：' + err);
  }
}

async function newTemplate() {
  const group = activeGroup();
  try {
    const created = await invoke('create_template', {
      title: '未命名模板',
      category: group.categories[0] || '未分类',
    });
    await refresh();
    openEdit(created);
    toast('已创建新模板');
  } catch (err) {
    toast('新建失败：' + err);
  }
}

/* ---------- 横版菜单：悬浮才弹出 ---------- */
$('menuItems').addEventListener('mouseover', (e) => {
  const btn = e.target.closest('.menu-item');
  if (!btn) return;
  if (btn.dataset.group === 'screenshot') return;
  if (btn.dataset.group === state.activeGroup && state.view !== 'bar') return;
  clearTimeout(menuHoverTimer);
  menuHoverTimer = setTimeout(() => openPopup(btn.dataset.group), 140);
});
$('menuItems').addEventListener('mouseleave', () => clearTimeout(menuHoverTimer));
$('menuItems').addEventListener('click', (e) => {
  const btn = e.target.closest('.menu-item');
  if (!btn) return;
  clearTimeout(menuHoverTimer);
  openPopup(btn.dataset.group);
});

$('menuBar').addEventListener('mouseenter', () => clearTimeout(closeTimer));
$('popup').addEventListener('mouseenter', () => clearTimeout(closeTimer));
document.querySelector('.assistant').addEventListener('mouseleave', () => {
  if (state.view !== 'popup' || !$('fillModal').hidden || !$('confirmModal').hidden) return;
  clearTimeout(closeTimer);
  closeTimer = setTimeout(closePopup, 800);
});

$('searchInput').addEventListener('input', (e) => {
  state.query = e.target.value;
  renderList();
});

/* ---------- 拖动头像排序 ---------- */
let sortDrag = null;
let suppressClick = false;

$('templateList').addEventListener('pointerdown', (e) => {
  if (e.button !== 0 || state.query.trim()) return;
  const avatar = e.target.closest('.avatar');
  if (!avatar) return;
  const item = avatar.closest('.tpl-item');
  if (!item) return;
  sortDrag = { id: item.dataset.id, item, avatar, startY: e.clientY, active: false, pointerId: e.pointerId };
});

document.addEventListener('pointermove', (e) => {
  if (!sortDrag) return;
  if (!sortDrag.active && Math.abs(e.clientY - sortDrag.startY) < 4) return;
  if (!sortDrag.active) {
    sortDrag.active = true;
    sortDrag.item.classList.add('dragging');
  }
  const siblings = [...$('templateList').querySelectorAll('.tpl-item:not(.dragging)')];
  let target = null;
  let after = false;
  for (const el of siblings) {
    const box = el.getBoundingClientRect();
    if (e.clientY < box.top + box.height / 2) { target = el; break; }
  }
  if (!target && siblings.length) { target = siblings[siblings.length - 1]; after = true; }
  siblings.forEach((el) => el.classList.remove('drop-before', 'drop-after'));
  if (target) target.classList.add(after ? 'drop-after' : 'drop-before');
  const list = $('templateList');
  if (target && !after) list.insertBefore(sortDrag.item, target);
  else if (target && after) list.insertBefore(sortDrag.item, target.nextSibling);
});

async function finishSort() {
  if (!sortDrag) return;
  const d = sortDrag;
  sortDrag = null;
  d.item.classList.remove('dragging');
  $('templateList').querySelectorAll('.drop-before, .drop-after').forEach((el) => el.classList.remove('drop-before', 'drop-after'));
  if (!d.active) return;
  suppressClick = true;
  setTimeout(() => { suppressClick = false; }, 0);
  const ids = [...$('templateList').querySelectorAll('.tpl-item')].map((el) => el.dataset.id);
  try {
    await invoke('reorder_templates', { ids });
    await refresh();
    toast('顺序已保存');
  } catch (err) {
    toast('排序失败：' + err);
    renderList();
  }
}

document.addEventListener('pointerup', finishSort);
document.addEventListener('pointercancel', finishSort);

$('templateList').addEventListener('click', (e) => {
  if (suppressClick) return;
  const item = e.target.closest('.tpl-item');
  if (!item) return;
  const t = state.templates.find((x) => x.id === item.dataset.id);
  if (!t) return;
  if (e.target.closest('[data-act="edit"]')) openEdit(t);
  else askFill(t, e.ctrlKey || e.metaKey);
});

$('moreBtn').addEventListener('click', () => newTemplate());

$('editBack').addEventListener('click', () => setEditing(false));
$('editCopy').addEventListener('click', () => {
  askFill({
    title: $('editTitle').value.trim() || '未命名模板',
    body: $('editBody').value,
    tags: [], description: '', category: $('editCategory').value.trim(), hotkey: '',
  }, false);
});
$('editSave').addEventListener('click', saveEdit);
$('editDelete').addEventListener('click', deleteEdit);

$('fillClose').addEventListener('click', closeFill);
$('fillCancel').addEventListener('click', closeFill);
$('fillCopy').addEventListener('click', confirmFill);
$('confirmCancel').addEventListener('click', () => closeConfirm(false));
$('confirmOk').addEventListener('click', () => closeConfirm(true));
$('fillFields').addEventListener('keydown', (e) => {
  if (e.key === 'Enter') { e.preventDefault(); confirmFill(); }
});

/* ---------- 设置 ---------- */
$('settingsBtn').addEventListener('click', async () => {
  if (state.view === 'settings') closeSettings();
  else await openSettings();
});
$('settingsBack').addEventListener('click', closeSettings);
$('settingsDone').addEventListener('click', () => { persistSettings(); closeSettings(); });
$('colorPicker').addEventListener('input', (e) => { state.settings.color = e.target.value; applyTheme(); persistSettings(); });
$('opacityRange').addEventListener('input', (e) => { state.settings.opacity = Number(e.target.value) / 100; applyTheme(); persistSettings(); });
$('colorSwatches').addEventListener('click', (e) => {
  const sw = e.target.closest('.swatch');
  if (!sw) return;
  state.settings.color = sw.dataset.color;
  applyTheme();
  persistSettings();
});
$('resetSettings').addEventListener('click', () => {
  state.settings = { color: '#4f7cff', opacity: 0.96, bar_width: 460 };
  applyTheme();
  persistSettings();
  resize(state.view === 'settings' ? 380 : state.view === 'popup' ? 420 : 48);
  toast('已恢复默认设置');
});

/* ---------- 拖动与窗口按钮 ---------- */
document.querySelector('.assistant').addEventListener('mousedown', (e) => {
  if (e.button !== 0) return;
  if (e.target.closest('button, input, textarea, .tpl-item, .swatch, .fill-modal, .confirm-modal, .toast')) return;
  invoke('start_drag');
});
$('hideBtn').addEventListener('click', () => invoke('hide_window'));
$('closeBtn').addEventListener('click', () => invoke('close_app'));

/* ---------- 快捷键 ---------- */
document.addEventListener('keydown', (e) => {
  const mod = e.ctrlKey || e.metaKey;
  if (e.key === 'Escape') {
    e.preventDefault();
    if (!$('confirmModal').hidden) { closeConfirm(false); return; }
    if (!$('fillModal').hidden) { closeFill(); return; }
    if (state.editing) { setEditing(false); return; }
    if (state.view === 'settings') { closeSettings(); return; }
    if (state.view === 'popup') closePopup();
  } else if (mod && e.key === ',') {
    e.preventDefault();
    if (state.view === 'settings') closeSettings();
    else openSettings();
  } else if (mod && e.key.toLowerCase() === 'k' && state.view === 'popup' && !state.editing) {
    e.preventDefault();
    $('searchInput').focus();
  } else if (mod && e.key === 'Enter' && state.view === 'popup') {
    e.preventDefault();
    if (state.editing) {
      askFill({ ...state.current, title: $('editTitle').value.trim() || '未命名模板', body: $('editBody').value }, true);
    } else {
      askFill(state.current, true);
    }
  } else if (mod && e.key.toLowerCase() === 's' && state.editing) {
    e.preventDefault();
    saveEdit();
  }
});

async function init() {
  try { state.settings = await invoke('get_settings'); } catch { /* 默认设置 */ }
  renderSwatches();
  applyTheme();
  await refresh();
  setView('bar');
  state.ready = true;
}

init();
