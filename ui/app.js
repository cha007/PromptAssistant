const invoke = (cmd, args = {}) => window.__TAURI_INTERNALS__.invoke(cmd, args);
const $ = (id) => document.getElementById(id);

const GROUPS = [
  { id: 'mode', label: '模式', icon: '◈', avatar: '🧩', categories: ['效率工具'] },
  { id: 'expert', label: '专家', icon: '✦', avatar: '👤', categories: ['角色设定'] },
  { id: 'skill', label: '技能', icon: '⚡', avatar: '🛠️', categories: ['编程开发'] },
  { id: 'connector', label: '连接器', icon: '⇄', avatar: '🔌', categories: ['写作润色'] },
  { id: 'history', label: '历史', icon: '◷', avatar: '🕘', categories: [] },
];

const state = {
  templates: [],
  groups: GROUPS,
  activeGroup: 'expert',
  query: '',
  view: 'collapsed',
  editing: false,
  current: null,
  historyItems: [],
  settings: { color: '#4f7cff', opacity: 0.96 },
  pinned: true,
};

let expandTimer = null;
let collapseTimer = null;
let toastTimer = null;
let pendingFill = null;
let lastWindowSize = '';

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

function hexToRgb(hex) {
  const m = String(hex || '').trim().replace('#', '');
  const full = m.length === 3 ? m.split('').map((c) => c + c).join('') : m;
  const n = parseInt(full, 16);
  if (Number.isNaN(n)) return [79, 124, 255];
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

const SWATCHES = ['#4f7cff', '#8b6cff', '#00a991', '#ff7a59', '#e0538a', '#2c3e50'];

function renderSwatches() {
  $('colorSwatches').innerHTML = SWATCHES.map(
    (c) => `<button class="swatch" data-color="${c}" style="background:${c}" title="${c}"></button>`
  ).join('');
}

function applyTheme() {
  const [r, g, b] = hexToRgb(state.settings.color);
  // 背景取主题色的 8% 与白色混合，保持清爽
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

function resize(width, height) {
  const key = `${width}x${height}`;
  if (key === lastWindowSize) return;
  lastWindowSize = key;
  invoke('set_window_size', { width, height });
}

function setView(view) {
  clearTimeout(expandTimer);
  clearTimeout(collapseTimer);
  state.view = view;
  $('collapsedBar').hidden = view !== 'collapsed';
  const showTitle = view !== 'collapsed';
  $('titlebar').hidden = !showTitle;
  $('expandedView').hidden = view !== 'expanded';
  $('settingsView').hidden = view !== 'settings';
  if (view === 'collapsed') resize(320, 52);
  else if (view === 'settings') resize(460, 380);
  else resize(560, 420);
}

function activeGroup() {
  return state.groups.find((g) => g.id === state.activeGroup) || state.groups[0];
}

function renderGroups() {
  $('groupRail').innerHTML = state.groups.map((g) => `
    <button class="group-item ${g.id === state.activeGroup ? 'active' : ''}" data-group="${g.id}" title="${g.label}">
      <span class="group-icon">${g.icon}</span>
      <span class="group-label">${g.label}</span>
      <span class="group-chevron">›</span>
    </button>`).join('');
}

function updateGroupActive(id) {
  state.activeGroup = id;
  document.querySelectorAll('.group-item').forEach((el) => {
    el.classList.toggle('active', el.dataset.group === id);
  });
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
      curr[j] = Math.min(
        prev[j] + 1,
        curr[j - 1] + 1,
        prev[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1)
      );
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

async function refreshHistory() {
  const items = await invoke('history_list');
  state.historyItems = items.map((h) => ({
    id: h.id,
    title: h.title,
    description: new Date(h.time * 1000).toLocaleString('zh-CN'),
    body: h.text,
    category: '历史',
    tags: [],
    hotkey: '',
  }));
}

function visibleTemplates() {
  if (state.activeGroup === 'history') {
    const q = state.query.trim().toLowerCase();
    if (!q) return state.historyItems;
    return state.historyItems.filter((t) =>
      [t.title, t.description, t.body].join(' ').toLowerCase().includes(q)
    );
  }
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
  $('moreBtn').textContent = state.activeGroup === 'history' ? '🗑 清空历史' : `＋ 新建${group.label}`;
  const items = visibleTemplates();
  if (!items.length) {
    const emptyText = state.activeGroup === 'history' ? '还没有复制记录' : `暂无${group.label}模板<br>点击下方按钮新建`;
    $('templateList').innerHTML = `<div class="empty">${emptyText}</div>`;
    return;
  }
  $('templateList').innerHTML = items.map((t) => `
    <div class="tpl-item" data-id="${escapeHtml(t.id)}">
      <div class="avatar">${group.avatar}</div>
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
  $('searchInput').hidden = editing;
  $('templateList').hidden = editing;
  $('moreBtn').hidden = editing;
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
  renderGroups();
  renderList();
}

async function copyTemplate(template, paste) {
  if (!template) { toast('请先选择一个模板'); return; }
  try {
    await invoke('copy_text', { text: template.body, paste, title: template.title });
    state.current = template;
    await refreshHistory();
    if (state.activeGroup === 'history') renderList();
    if (!paste) toast('已复制，按 Ctrl+V 粘贴');
  } catch (err) {
    toast('复制失败：' + err);
  }
}

/* ---------- {{变量}} / {?变量} 填充 ---------- */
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
  if (!window.confirm(`确定删除「${state.current.title}」吗？`)) return;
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

/* ---------- 悬停展开 / 移出收起 ---------- */
function expand() {
  if (state.view !== 'collapsed') return;
  clearTimeout(collapseTimer);
  setView('expanded');
  renderList();
}

function collapse() {
  if (state.view !== 'expanded') return;
  if (state.editing && !window.confirm('有未保存的修改，确定收起吗？')) return;
  setEditing(false);
  setView('collapsed');
}

$('collapsedBar').addEventListener('mouseenter', () => {
  clearTimeout(collapseTimer);
  if (state.view === 'collapsed') expandTimer = setTimeout(expand, 120);
});
$('collapsedBar').addEventListener('mouseleave', () => clearTimeout(expandTimer));
$('titlebar').addEventListener('mouseenter', () => clearTimeout(collapseTimer));
$('expandedView').addEventListener('mouseenter', () => clearTimeout(collapseTimer));
$('expandedView').addEventListener('mouseleave', () => {
  if (state.view === 'expanded') collapseTimer = setTimeout(collapse, 700);
});

/* ---------- 菜单与列表交互 ---------- */
let groupHoverTimer = null;
$('groupRail').addEventListener('click', (e) => {
  const btn = e.target.closest('.group-item');
  if (!btn) return;
  clearTimeout(groupHoverTimer);
  updateGroupActive(btn.dataset.group);
  state.query = '';
  $('searchInput').value = '';
  setEditing(false);
  requestAnimationFrame(renderList);
});
$('groupRail').addEventListener('mouseover', (e) => {
  const btn = e.target.closest('.group-item');
  if (!btn || btn.dataset.group === state.activeGroup) return;
  clearTimeout(groupHoverTimer);
  groupHoverTimer = setTimeout(() => {
    updateGroupActive(btn.dataset.group);
    state.query = '';
    $('searchInput').value = '';
    setEditing(false);
    requestAnimationFrame(renderList);
  }, 160);
});
$('groupRail').addEventListener('mouseleave', () => clearTimeout(groupHoverTimer));

$('templateList').addEventListener('click', (e) => {
  const item = e.target.closest('.tpl-item');
  if (!item) return;
  const t = [...state.templates, ...state.historyItems].find((x) => x.id === item.dataset.id);
  if (!t) return;
  if (e.target.closest('[data-act="edit"]')) openEdit(t);
  else askFill(t, e.ctrlKey || e.metaKey);
});

$('searchInput').addEventListener('input', (e) => {
  state.query = e.target.value;
  renderList();
});

$('fillClose').addEventListener('click', closeFill);
$('fillCancel').addEventListener('click', closeFill);
$('fillCopy').addEventListener('click', confirmFill);
$('fillFields').addEventListener('keydown', (e) => {
  if (e.key === 'Enter') { e.preventDefault(); confirmFill(); }
});

$('moreBtn').addEventListener('click', async () => {
  if (state.activeGroup === 'history') {
    if (!window.confirm('确定清空复制历史吗？')) return;
    await invoke('history_clear');
    await refreshHistory();
    renderList();
    toast('历史已清空');
    return;
  }
  newTemplate();
});
$('editBack').addEventListener('click', () => setEditing(false));
$('editCopy').addEventListener('click', () => {
  askFill({
    title: $('editTitle').value.trim() || '未命名模板',
    body: $('editBody').value,
    tags: [],
    description: '',
    category: $('editCategory').value.trim(),
    hotkey: '',
  }, false);
});
$('editSave').addEventListener('click', saveEdit);
$('editDelete').addEventListener('click', deleteEdit);

/* ---------- 设置 ---------- */
function openSettings() {
  if (state.editing && !window.confirm('有未保存的修改，确定去设置吗？')) return;
  setEditing(false);
  setView('settings');
}

function closeSettings() {
  setView('expanded');
}

$('barSettingsBtn').addEventListener('click', openSettings);
$('settingsBtn').addEventListener('click', openSettings);
$('settingsBack').addEventListener('click', closeSettings);
$('settingsDone').addEventListener('click', () => {
  persistSettings();
  closeSettings();
});
$('collapseBtn').addEventListener('click', collapse);

$('colorPicker').addEventListener('input', (e) => {
  state.settings.color = e.target.value;
  applyTheme();
  persistSettings();
});
$('opacityRange').addEventListener('input', (e) => {
  state.settings.opacity = Number(e.target.value) / 100;
  applyTheme();
  persistSettings();
});
$('colorSwatches').addEventListener('click', (e) => {
  const sw = e.target.closest('.swatch');
  if (!sw) return;
  state.settings.color = sw.dataset.color;
  applyTheme();
  persistSettings();
});
$('resetSettings').addEventListener('click', () => {
  state.settings = { color: '#4f7cff', opacity: 0.96 };
  applyTheme();
  persistSettings();
  toast('已恢复默认设置');
});

/* ---------- 空白区域拖动窗体 ---------- */
document.querySelector('.assistant').addEventListener('mousedown', (e) => {
  if (e.button !== 0) return;
  if (e.target.closest('button, input, textarea, .tpl-item, .group-item, .swatch, .fill-modal, .toast')) return;
  invoke('start_drag');
});

/* ---------- 窗口按钮 ---------- */
$('pinBtn').addEventListener('click', async () => {
  try {
    state.pinned = await invoke('set_pin', { pinned: !state.pinned });
    $('pinBtn').style.opacity = state.pinned ? '1' : '.45';
    toast(state.pinned ? '已置顶' : '已取消置顶');
  } catch (err) { toast('操作失败：' + err); }
});
$('hideBtn').addEventListener('click', () => invoke('hide_window'));
$('closeBtn').addEventListener('click', () => invoke('close_app'));

document.addEventListener('keydown', (e) => {
  const mod = e.ctrlKey || e.metaKey;
  if (e.key === 'Escape') {
    e.preventDefault();
    if (!$('fillModal').hidden) { closeFill(); return; }
    if (state.view === 'settings') closeSettings();
    else if (state.editing) setEditing(false);
    else collapse();
  } else if (mod && e.key.toLowerCase() === 's' && state.editing) {
    e.preventDefault();
    saveEdit();
  } else if (mod && e.key === 'Enter' && state.view === 'expanded') {
    e.preventDefault();
    if (state.editing) {
      askFill({
        ...state.current,
        title: $('editTitle').value.trim() || '未命名模板',
        body: $('editBody').value,
      }, true);
    } else {
      askFill(state.current, true);
    }
  } else if (mod && e.key.toLowerCase() === 'k' && state.view === 'expanded') {
    e.preventDefault();
    $('searchInput').focus();
  } else if (mod && e.key === ',') {
    e.preventDefault();
    if (state.view === 'settings') closeSettings();
    else openSettings();
  }
});

async function init() {
  try {
    state.settings = await invoke('get_settings');
  } catch { /* 使用默认设置 */ }
  renderSwatches();
  applyTheme();
  await refresh();
  await refreshHistory();
  setView('collapsed');
}

init();
