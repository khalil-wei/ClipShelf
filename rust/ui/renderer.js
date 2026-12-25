const { palette, titleFor, queryItems, relativeTime } = window.ClipModel;
const $ = selector => document.querySelector(selector);
const node = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text !== undefined) e.textContent = text; return e; };
const icon = window.clipIcon;
let state = { items: [], groups: [], paused: false, settings: {}, status: {} };
const isMac = () => state.status.platform === 'macos';
const macKeys = { Cmd: '⌘', Ctrl: '⌘', Option: '⌥', Alt: '⌥', Shift: '⇧', Delete: '⌫' };
const shortcutLabel = keys => isMac() ? keys.split(/[+ ]/).map(key => macKeys[key] || key).join('') : keys;
const primaryModifier = () => isMac() ? 'Meta' : 'Control';
let tab = 'all', visible = [], primary = null, anchor = null, selection = new Set(), groupEdit = null, groupColor = palette[0], previewId = null, previewMode = 'view';
let previewRequest=0, imageScale=1, imagePan=null, imageWorking=false;
let toastTimer, renderFrame, wheelFrame, wheelTarget = 0, animation, tabsKey = '', sourcesKey = '', previousError = '', lastScroll = 0;
const cards = new Map(), viewport = $('#cards'), track = $('#cards-track'), menu = $('#context-menu');
let menuTrigger;
const typeLabels = { text: '文本', code: '代码', link: '链接', color: '颜色', image: '图片' };
const sourceNames = { chrome: 'Chrome', msedge: 'Microsoft Edge', firefox: 'Firefox', Code: 'Visual Studio Code', notepad: '记事本', WindowsTerminal: 'Windows Terminal', WINWORD: 'Word', EXCEL: 'Excel', POWERPNT: 'PowerPoint', electron: 'ClipShelf' };
const sourceName = value => isMac() ? (value || '') : (sourceNames[value] || value || '本机');
const reduced = () => state.settings.reduceMotion || matchMedia('(prefers-reduced-motion: reduce)').matches;
function macTime(time) {
  const date = new Date(time), now = new Date();
  if (date.toDateString() === now.toDateString()) {
    return date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', hour12: false });
  }
  return relativeTime(time);
}
const dimensions = () => {
  const style = getComputedStyle(document.documentElement);
  const width = parseFloat(style.getPropertyValue('--card-width')) || 250;
  const rawGap = parseFloat(style.getPropertyValue('--gap'));
  const gap = Number.isFinite(rawGap) ? rawGap : 20;
  return { width, stride: width + gap, paper: style.getPropertyValue('--paper').trim() };
};
function colorSwatch(value, paper) {
  const channels = color => (color.length === 4 ? [...color.slice(1)].map(digit => digit + digit) : color.slice(1).match(/../g)).map(hex => parseInt(hex, 16));
  const [red, green, blue, alpha = 255] = channels(value);
  const surface = channels(paper), opacity = alpha / 255;
  const rgb = [red, green, blue].map((channel, index) => Math.round(channel * opacity + surface[index] * (1 - opacity)));
  const [r, g, b] = rgb.map(channel => {
    const srgb = channel / 255;
    return srgb <= 0.04045 ? srgb / 12.92 : ((srgb + 0.055) / 1.055) ** 2.4;
  });
  const luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return { background: `rgb(${rgb.join(', ')})`, ink: (luminance + 0.05) / 0.05 >= 1.05 / (luminance + 0.05) ? '#000' : '#fff' };
}
function notice(text) { $('#feedback').textContent = text; clearTimeout(toastTimer); toastTimer = setTimeout(() => { $('#feedback').textContent = ''; }, 6000); }
const errorText = error => typeof error === 'string' ? error : error?.message || '操作失败，请重试';
const shelfReceiver=new window.ShelfReceiver({
  fetchState:()=>window.clips.state(),
  onError:error=>notice(errorText(error)),
  onState(next){state=next;if(!['all','star',...state.groups.map(g=>g.id)].includes(tab))tab='all';scheduleRender();}
});
function receive(next){shelfReceiver.receive(next);}
const shelfSearch=new window.ShelfSearch({fetchMatches:query=>window.clips.search(query),onResult:scheduleRender,onError:error=>notice(errorText(error))});
let pendingSelection;
async function mutate(action, id, value, quiet = false) {
  let result;
  try { result = await window.clips.mutate(action, id, value); }
  catch (error) { result = { ok: false, error: errorText(error) }; }
  if (!result.ok) { if (!quiet) notice(result.error); }
  else if (result.state) receive(result.state);
  return result;
}
function scheduleRender() { cancelAnimationFrame(renderFrame); renderFrame = requestAnimationFrame(render); }
function closeMenus(restoreFocus = true) {
  const focused = menu.contains(document.activeElement);
  menu.hidden = true;
  if (menuTrigger?.getAttribute('aria-haspopup') === 'menu') menuTrigger.setAttribute('aria-expanded', 'false');
  if (restoreFocus && focused) {
    const fallback = viewport.hidden ? $('#search') : viewport;
    (menuTrigger?.isConnected ? menuTrigger : fallback).focus({ preventScroll: true });
  }
  menuTrigger = null;
}
function showMenu(trigger, x, y) {
  menuTrigger = trigger;
  if (trigger.getAttribute('aria-haspopup') === 'menu') trigger.setAttribute('aria-expanded', 'true');
  menu.hidden = false;
  menu.style.left = Math.max(8, Math.min(x, innerWidth - menu.offsetWidth - 8)) + 'px';
  menu.style.top = Math.max(8, Math.min(y, innerHeight - menu.offsetHeight - 8)) + 'px';
  menu.querySelector('[role=menuitem]')?.focus({ preventScroll: true });
}
function menuItem(glyph, label, action, key = '', danger = false) {
  const button = node('button', danger ? 'danger' : '');
  button.setAttribute('role', 'menuitem');
  button.tabIndex = -1;
  button.append(icon(glyph, 14), document.createTextNode(label));
  if (key) button.append(node('small', '', shortcutLabel(key)));
  button.onclick = () => { closeMenus(); action(); };
  return button;
}
function closeDialogs() { document.querySelectorAll('dialog[open]').forEach(d => d.close()); }
function animateShelf(open) {
  animation?.cancel();
  const shell = $('#shell');
  if (reduced()) { shell.style.opacity = open ? '1' : '0'; return; }
  shell.style.opacity = '1';
  animation = shell.animate(open ? [{ opacity: 0, transform: 'translateY(28px)' }, { opacity: 1, transform: 'translateY(0)' }] : [{ opacity: 1, transform: 'translateY(0)' }, { opacity: 0, transform: 'translateY(24px)' }], { duration: open ? 235 : 125, easing: open ? 'cubic-bezier(.16,1,.3,1)' : 'cubic-bezier(.4,0,1,1)', fill: 'forwards' });
}
function refreshTabs() {
  const key = JSON.stringify([tab, isMac(), state.groups]); if (key === tabsKey) return; tabsKey = key;
  const host = $('#tabs'), focused = host.contains(document.activeElement);
  host.replaceChildren();
  [{ id: 'all', name: isMac() ? '历史' : '剪贴板', icon: 'history' }, { id: 'star', name: '收藏', icon: 'star' }, ...state.groups].forEach(group => {
    const b = node('button', group.id === tab ? 'active' : ''); b.dataset.tab = group.id; b.setAttribute('role', 'tab'); b.setAttribute('aria-selected', String(group.id === tab)); b.tabIndex = group.id === tab ? 0 : -1;
    if (group.icon) b.append(icon(group.icon, 14)); else { const dot = node('span', 'dot'); dot.style.setProperty('--pin-color', group.color); b.append(dot); }
    b.append(node('span', 'tab-label', group.name)); b.onclick = () => switchTab(group.id);
    b.oncontextmenu = event => { event.preventDefault(); if (!group.icon) { switchTab(group.id); openGroup(group.id); } };
    if (!group.icon) {
      b.draggable = true; b.ondragstart = event => { event.stopPropagation(); event.dataTransfer.effectAllowed = 'move'; event.dataTransfer.setData('application/x-clipshelf-group', group.id); };
      b.ondragover = event => { if (event.dataTransfer.types.includes('application/x-clipshelf') || event.dataTransfer.types.includes('application/x-clipshelf-group')) { event.preventDefault(); event.dataTransfer.dropEffect = event.dataTransfer.types.includes('application/x-clipshelf-group') ? 'move' : 'copy'; b.classList.add('drag-over'); } };
      b.ondragleave = () => b.classList.remove('drag-over');
      b.ondrop = async event => { event.preventDefault(); b.classList.remove('drag-over'); try { const movingGroup = event.dataTransfer.getData('application/x-clipshelf-group'); if (movingGroup) { await mutate('group-move', movingGroup, {beforeId:group.id,after:host.getAttribute('aria-orientation') === 'vertical' ? event.clientY > b.getBoundingClientRect().y + b.offsetHeight / 2 : event.clientX > b.getBoundingClientRect().x + b.offsetWidth / 2}); return; } const ids = JSON.parse(event.dataTransfer.getData('application/x-clipshelf')); const r = await mutate('group-set', ids, group.id); if (r.ok) notice('已加入「' + group.name + '」'); } catch { notice('无法识别拖入的内容'); } };
    }
    host.append(b);
  });
  const active = host.querySelector('[aria-selected=true]');
  if (focused) active?.focus();
  if (isMac()) active?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
}
function switchTab(next) { tab = next; primary = null; anchor = null; pendingSelection = null; selection.clear(); resetScroll(); render(); }
function resetScroll() { cancelAnimationFrame(wheelFrame); wheelFrame = 0; viewport.scrollLeft = 0; wheelTarget = 0; }
function render() {
  cancelAnimationFrame(renderFrame);renderFrame=0;
  const settings = state.settings;
  if (isMac() && !document.documentElement.classList.contains('macos')) {
    document.documentElement.classList.add('macos');
    $('#about').replaceChildren(icon('layers', 17), node('span', '', 'ClipShelf'));
    $('#search').placeholder = '搜索';
    $('#item-title').placeholder = '片段名称';
    $('#group-name').placeholder = '例如：工作、灵感';
    $('#about-heading').tabIndex = -1;
    $('#about-heading').autofocus = true;
    const shortcuts = $('.shelf-shortcuts');
    shortcuts.replaceChildren();
    for (const [keys, label, cls] of [
      [['←', '→'], '浏览'],
      [['↵'], '粘贴'],
      [['⌘ D'], '收藏'],
      [['⌘ 1–9'], '快速粘贴', 'shortcut-right'],
    ]) {
      const span = node('span', cls || '');
      for (const k of keys) span.append(node('kbd', '', k));
      span.append(document.createTextNode(' ' + label));
      shortcuts.append(span);
    }
    $('.shelf-shortcuts').before($('.collection-line'));
    for (const hint of document.querySelectorAll('[data-shortcut]')) {
      if (hint.title) hint.title = hint.title.replace(/Ctrl\+\S+$/, shortcutLabel);
      else hint.textContent = shortcutLabel(hint.textContent);
    }
    $('#about-settings').textContent = '关于';
  }
  document.documentElement.classList.toggle('dark', settings.theme === 'dark' || settings.theme === 'system' && state.status.dark);
  document.documentElement.classList.toggle('compact', settings.compact || window.innerHeight < (isMac() ? 290 : 345));
  document.documentElement.classList.toggle('reduced-motion', !!settings.reduceMotion);
  refreshTabs();
  $('.toolbar-collections').classList.toggle('has-groups', state.groups.length > 0);
  const sources = [...new Set(state.items.map(x => x.source).filter(Boolean))].sort(); const key = sources.join('\n');
  if (isMac()) $('#source-filter-field').hidden = !sources.length;
  if (sourcesKey !== key) { const selectedSource = $('#source-filter').value; sourcesKey = key; $('#source-filter').replaceChildren(new Option('全部应用', ''), ...sources.map(s => new Option(sourceName(s), s))); if (sources.includes(selectedSource)) $('#source-filter').value = selectedSource; }
  const query=$('#search').value, searching=!!query.trim(), matches=shelfSearch.matches(query,state.searchRevision);
  // 重查同一关键词时只暂存选择，结果返回前不允许快捷键操作尚未确认的记录。
  if (searching && !matches) {
    if (selection.size) pendingSelection = { query, selection, primary, anchor };
  } else {
    if (pendingSelection?.query === query) ({ selection, primary, anchor } = pendingSelection);
    pendingSelection = null;
  }
  visible = searching && !matches ? [] : queryItems(state.items, { tab, kind: $('#kind-filter').value, days: Number($('#days-filter').value), source: $('#source-filter').value, order: state.groups.find(g => g.id === tab)?.order || [], matches });
  viewport.setAttribute('aria-busy',String(searching&&!matches));
  const ids = new Set(visible.map(x => x.id)); selection = new Set([...selection].filter(id => ids.has(id)));
  if (!ids.has(primary)) primary = selection.values().next().value ?? visible[0]?.id ?? null;
  if (!selection.size && primary) selection.add(primary);
  if (!ids.has(anchor)) anchor = primary;
  $('#section-title').textContent = tab === 'all' ? '剪贴板历史' : tab === 'star' ? '我的收藏' : state.groups.find(g => g.id === tab)?.name || '';
  $('#count').textContent = visible.length + ' 项'; $('#multi-count').textContent = selection.size > 1 ? '已选 ' + selection.size + ' 项' : '';
  $('#remove-group').hidden = $('#edit-group').hidden = tab === 'all' || tab === 'star'; $('#undo').hidden = !state.status.canUndo;
  $('#pause').replaceChildren(icon(state.paused ? 'play' : 'pause', 12), document.createTextNode(state.paused ? '继续记录' : '暂停'));
  $('#pause').hidden = isMac() && !state.paused;
  $('#pause-duration').hidden = isMac();
  const recording = $('#recording');
  const permissionDenied = !state.paused && state.status.capturePermissionDenied;
  const sourceBlocked = !state.paused && state.status.captureBlocked;
  recording.classList.toggle('protected', !!(permissionDenied || sourceBlocked));
  recording.classList.toggle('paused', state.paused);
  recording.classList.toggle('recording-idle', isMac() && !state.paused && !permissionDenied && !sourceBlocked && !state.status.reconnecting);
  let label = '本地记录', tip = isMac() ? '本地记录中（仅本机加密保存）' : '';
  if (state.paused) {
    label = state.pauseUntil ? '已暂停 · ' + new Date(state.pauseUntil).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }) + ' 恢复' : '已暂停';
  } else if (permissionDenied) {
    label = '权限受限'; tip = '在系统设置中允许 ClipShelf 访问剪贴板，之后重新复制内容。';
  } else if (sourceBlocked) {
    label = '来源未确认 · 保护中';
    tip = isMac() ? '来源无法确认，已按应用排除规则跳过采集' : '来源无法确认，已按应用排除规则停止采集；助手恢复后自动重试';
  } else if (state.status.reconnecting) {
    label = '本地记录 · 助手恢复中'; tip = 'Windows 助手自动重连中';
  }
  recording.title = tip;
  recording.replaceChildren(node('i'), document.createTextNode(label));
  $('#clear-search').hidden = !$('#search').value; $('#compact').classList.toggle('active', !!settings.compact);
  const pinned = !settings.hideOnBlur;
  $('#pin-shelf').classList.toggle('active', pinned);
  $('#pin-shelf').setAttribute('aria-pressed', String(pinned));
  $('#pin-shelf').title = pinned ? '已固定（点击取消固定）' : '固定面板（点击其他窗口不收起）';
  $('#activation-key').textContent = shortcutLabel(settings.shortcut || 'Ctrl+Shift+V').replaceAll('+', ' ');
  const filtered = searching || $('#kind-filter').value !== 'all' || Number($('#days-filter').value) || $('#source-filter').value;
  $('#filters-toggle').classList.toggle('active', !!filtered || !$('#filters').hidden);
  $('#shelf-more').classList.toggle('has-filters', !!filtered || !$('#filters').hidden);
  $('#empty').hidden = visible.length > 0; viewport.hidden = !visible.length;
  if (!visible.length) {
    const empty = window.ClipModel.emptyState({ tab, filtered, pending: searching && !matches, paused: state.paused, status: state.status, settings });
    $('#empty h2').textContent = empty.heading;
    $('#empty p').textContent = empty.detail;
    $('#empty-shortcuts').hidden = !empty.showShortcuts;
  }
  if (state.status.error && state.status.error !== previousError) notice(state.status.error); previousError = state.status.error;
  const queue = state.stack || []; $('#stack-bar').hidden = !queue.length; $('#stack-count').textContent = '顺序粘贴 · ' + queue.length + ' 项'; $('#stack-next-title').textContent = queue[0]?.title || ''; $('#stack-next').title = state.status.stackShortcut ? `${shortcutLabel('Ctrl+Alt+P')}：在目标窗口粘贴下一项` : '快捷键未注册，可从面板操作';
  renderWindow();
}
function renderWindow() {
  const { width, stride, paper } = dimensions();
  track.style.width = Math.max(0, visible.length * stride - (stride - width)) + 'px';
  const start = Math.max(0, Math.floor(viewport.scrollLeft / stride) - 3), end = Math.min(visible.length, Math.ceil((viewport.scrollLeft + viewport.clientWidth) / stride) + 4);
  const indices = new Set(); for (let index = start; index < end; index++) indices.add(index);
  const primaryIndex = visible.findIndex(x => x.id === primary); if (primaryIndex >= 0) indices.add(primaryIndex);
  const keep = new Set();
  for (const index of indices) {
    const item = visible[index]; if (!item) continue; keep.add(item.id);
    const groupLabel = item.kind !== 'image' && item.groups.length ? item.groups.map(id => state.groups.find(g => g.id === id)?.name).filter(Boolean).join(' · ') : '';
    const hit = shelfSearch.hits?.get(item.id);
    const fingerprint = JSON.stringify([isMac(), item.text, item.textLength, item.title, item.kind, item.mediaId, item.hasFormatting, item.starred, groupLabel, item.source, item.sourceBundle, item.updated, item.kind === 'color' ? paper : '', hit, shelfSearch.words]);
    let card = cards.get(item.id);
    if (!card || card.dataset.fingerprint !== fingerprint) {
      const old = card; card = createCard(item, groupLabel, paper, hit); card.dataset.fingerprint = fingerprint; cards.set(item.id, card);
      if (old) {
        const focused = document.activeElement;
        const actionIndex = [...old.querySelectorAll('button')].indexOf(focused);
        old.replaceWith(card);
        if (focused === old) {
          card.tabIndex = -1;
          card.focus({ preventScroll: true });
        } else if (actionIndex >= 0) {
          card.querySelectorAll('button')[actionIndex]?.focus({ preventScroll: true });
        }
      } else { track.append(card); if (!reduced() && performance.now()-lastScroll>160 && index >= start && index < end) card.firstElementChild.animate([{ opacity: 0, transform: 'translateY(8px)' }, { opacity: 1, transform: 'translateY(0)' }], { duration: 200, easing: 'cubic-bezier(.2,.8,.2,1)' }); }
    }
    card.setAttribute('aria-posinset', index + 1);
    card.setAttribute('aria-setsize', visible.length);
    card.style.transform = `translate3d(${index * stride}px,0,0)`;
    card.classList.toggle('selected', item.id === primary); card.classList.toggle('multi-selected', selection.has(item.id) && item.id !== primary);
    card.setAttribute('aria-selected', String(selection.has(item.id))); card.tabIndex = item.id === primary ? 0 : -1;
    const badge = card.querySelector('.quick-number'); badge.textContent = index < 9 ? String(index + 1) : ''; badge.hidden = index >= 9;
  }
  for (const [id, card] of cards) if (!keep.has(id)) { card.remove(); cards.delete(id); }
  if (primary && cards.has(primary)) viewport.setAttribute('aria-activedescendant', 'clip-' + primary); else viewport.removeAttribute('aria-activedescendant');
}
const sourceIcons = new Map();
const originLabel = item => item.source ? '来自 ' + item.source : '';
function cardOrigin(item) {
  const origin = node('span', 'card-origin');
  const label = node('span', 'origin-name', originLabel(item));
  origin.append(label);
  origin.title = originLabel(item) + '（根据剪贴板或复制时的前台应用识别）';
  const bundle = item.sourceBundle;
  if (!bundle) return origin;
  // 同一应用的可见卡片共用一次图标请求，名称无需等待图标。
  if (!sourceIcons.has(bundle)) {
    if (sourceIcons.size >= 64) sourceIcons.delete(sourceIcons.keys().next().value);
    sourceIcons.set(bundle, window.clips.sourceIcon(item.id, bundle).catch(() => null));
  }
  sourceIcons.get(bundle).then(url => {
    if (!url || !origin.isConnected) return;
    const image = node('img', 'origin-icon');
    image.alt = ''; image.draggable = false;
    image.onload = () => { label.textContent = item.source; origin.prepend(image); };
    image.src = url;
  });
  return origin;
}
function highlightMatches(host, ranges = []) {
  const original = host.textContent, lower = original.toLowerCase();
  const marked = new Uint8Array(lower.length);
  // 后端范围覆盖被卡片截断的长词，局部查找补齐可见片段中的重复命中。
  for (const [start, end] of ranges) marked.fill(1, start, end);
  for (const word of shelfSearch.words) {
    for (let at = lower.indexOf(word); at !== -1; at = lower.indexOf(word, at + 1)) {
      marked.fill(1, at, at + word.length);
    }
  }
  if (!marked.includes(1)) return;
  // 仅替换文本节点，保留代码语法着色，也不把剪贴板内容当作 HTML。
  const walker = document.createTreeWalker(host, NodeFilter.SHOW_TEXT);
  const nodes = [];
  while (walker.nextNode()) nodes.push(walker.currentNode);
  let offset = 0;
  for (const text of nodes) {
    const parts = [];
    let run = '', active = false;
    for (const ch of text.data) {
      const width = lower.length === original.length ? ch.length : ch.toLowerCase().length;
      const match = !!marked[offset] || (width > 1 && !!marked[offset + 1]);
      offset += width;
      if (match !== active) {
        if (run) parts.push(active ? node('mark', '', run) : run);
        active = match;
        run = '';
      }
      run += ch;
    }
    if (run) parts.push(active ? node('mark', '', run) : run);
    if (parts.length > 1 || active) text.replaceWith(...parts);
  }
}
function createCard(item, groupLabel, paper, hit) {
  const card = node('article', 'card ' + item.kind); card.id = 'clip-' + item.id; card.dataset.id = item.id; card.setAttribute('role', 'option'); card.setAttribute('aria-label', titleFor(item) + (isMac() && item.source ? '，' + originLabel(item) : '') + (item.starred ? '，已收藏' : '')); card.draggable = true;
  const surface = node('div', 'card-surface'), head = node('div', 'card-head');
  if (isMac()) head.append(node('time', '', macTime(item.updated)));
  else head.append(node('span', '', typeLabels[item.kind]), node('time', '', relativeTime(item.updated)));
  if (item.starred) { const pin = node('span', 'pin-mark'); pin.title = '已收藏'; pin.append(icon('star', 12)); head.append(pin); }
  if (!isMac()) {
    const source = node('span', 'source-badge', sourceName(item.source).slice(0, 1).toUpperCase());
    source.title = sourceName(item.source); head.append(source);
  }
  const content = node('div', 'card-content');
  const preview = hit?.snippet ?? item.text;
  if (item.kind === 'image') {
    const image = node('img', 'image-thumbnail'); image.alt = titleFor(item); image.decoding = 'async'; content.append(image);
    const showError = message => content.replaceChildren(node('span', 'image-error', message || '无法读取图片'));
    image.onerror = () => showError();
    window.clips.image(item.id, true).then(result => { if (result.ok) image.src = result.dataUrl; else showError(result.error); }).catch(error => showError(errorText(error)));
  } else if (item.kind === 'link') {
    const art = node('div', 'link-art');
    if (isMac()) {
      const host = titleFor(item), letter = host.match(/[a-z0-9\u4e00-\u9fa5]/i)?.[0]?.toUpperCase();
      if (letter) {
        const badge = node('span', 'link-initial', letter);
        let hash = 0; for (const ch of host) hash = (hash * 31 + ch.charCodeAt(0)) % 360;
        art.style.setProperty('--site-hue', String(hash));
        art.append(badge);
      }
      art.append(icon('link', 14));
    } else art.append(icon('globe', 54));
    const caption = node('div', 'link-caption'); caption.append(node('strong', '', titleFor(item)), node('small', '', hit ? preview : preview.trim())); content.append(art, caption);
  } else if (item.kind === 'color') {
    const color = item.text.trim(), swatch = colorSwatch(color, paper);
    surface.style.setProperty('--clip-color', swatch.background);
    surface.style.setProperty('--swatch-ink', swatch.ink);
    content.textContent = color.toUpperCase();
  } else if (item.kind === 'code') {
    const code = preview.slice(0, 650), regex = /(\/\/[^\n]*|#[^\n]*$|"[^"\n]*"|'[^'\n]*'|\b(?:func|struct|var|fn|pub|const|let|function|return|import|export|class|def|if|else|async|await|public|private|new|true|false|null)\b)/gm;
    const codeHost = isMac() ? node('div', 'code-body-wrap') : content;
    let cursor = 0, match; while ((match = regex.exec(code))) { codeHost.append(document.createTextNode(code.slice(cursor, match.index))); codeHost.append(node('span', match[0].startsWith('//') || match[0].startsWith('#') ? 'syntax-comment' : /^["']/.test(match[0]) ? 'syntax-string' : 'syntax-keyword', match[0])); cursor = regex.lastIndex; } codeHost.append(document.createTextNode(code.slice(cursor)));
    if (isMac()) { const kindMark = node('span', 'timeline-kind'); kindMark.append(icon('code', 14)); content.append(kindMark, codeHost); }
  } else {
    const text = preview.slice(0, 600), newline = hit ? -1 : text.indexOf('\n'), firstLine = newline < 0 ? '' : text.slice(0, newline);
    if (item.title || firstLine.trim() && firstLine.length < 70) {
      content.append(node('strong', item.title ? 'card-title' : 'card-title card-title-auto', item.title || firstLine.trim()), node('span', 'card-body', item.title ? text : text.slice(newline + 1).trimStart()));
    }
    else content.textContent = text;
  }
  surface.append(head);
  if (hit) {
    const title = content.querySelector('strong');
    if (title) highlightMatches(title);
    else if (hit.titleHit && hit.priority === 2) {
      const label = node('strong', 'match-title', item.title);
      label.title = item.title;
      highlightMatches(label);
      surface.append(label);
    }
    const body = content.querySelector('small, .card-body, .code-body-wrap') || content;
    highlightMatches(body, item.kind === 'color' ? [] : hit.bodyRanges);
  }
  const foot = node('div', 'card-foot');
  if (hit?.priority === 2 || (hit?.priority === 1 && !['text', 'link'].includes(item.kind))) {
    const source = hit.priority === 2;
    const label = node('span', 'card-label match-label', source ? item.source : item.title);
    label.title = label.textContent;
    highlightMatches(label);
    const sourceOnly = source && !hit.titleHit && !hit.bodyRanges.length;
    foot.append(node('span', 'match-field', source ? (sourceOnly ? '仅来源匹配' : '来源') : '标题'), label);
  } else if (isMac()) {
    if (item.source) foot.append(cardOrigin(item));
  } else {
    foot.append(node('span', 'card-label', item.kind === 'image' ? `${item.width} × ${item.height}` : groupLabel || sourceName(item.source)));
  }
  if (item.hasFormatting) { const formatted = node('span', 'format-badge', 'Aa'); formatted.title = '保留原始格式 · Shift+Enter 以纯文本粘贴'; foot.append(formatted); }
  const actions = node('span', 'card-actions');
  for (const [name, title, action] of [['copy', '复制', () => use([item.id], true)], ['star', item.starred ? '取消收藏' : '收藏', () => mutate('star', item.id)], ['more', '更多操作', event => contextMenu(event, item.id)]]) {
    const b = node('button'); b.title = title; b.setAttribute('aria-label', name === 'star' ? '收藏' : title);
    if (name === 'star') b.setAttribute('aria-pressed', String(item.starred));
    if (name === 'more') { b.setAttribute('aria-haspopup', 'menu'); b.setAttribute('aria-expanded', 'false'); }
    b.append(icon(name, 14)); b.onclick = event => { event.stopPropagation(); action(event); }; b.ondblclick = event => event.stopPropagation(); actions.append(b);
  }
  foot.append(actions, node('span', 'quick-number')); surface.append(content, foot); card.append(surface);
  card.onclick = event => selectItem(item.id, event.ctrlKey || event.metaKey, event.shiftKey);
  card.ondblclick = event => { event.preventDefault(); selectItem(item.id); use([item.id]); };
  card.oncontextmenu = event => contextMenu(event, item.id);
  card.ondragstart = event => { if (!selection.has(item.id)) selectItem(item.id); event.dataTransfer.effectAllowed = 'copyMove'; event.dataTransfer.setData('application/x-clipshelf', JSON.stringify([...selection])); };
  card.ondragover = event => { if (state.groups.some(g=>g.id===tab) && event.dataTransfer.types.includes('application/x-clipshelf')) { event.preventDefault(); event.dataTransfer.dropEffect='move'; card.classList.add('reorder-target'); } };
  card.ondragleave = () => card.classList.remove('reorder-target');
  card.ondrop = async event => { event.preventDefault(); card.classList.remove('reorder-target'); try { const ids=JSON.parse(event.dataTransfer.getData('application/x-clipshelf')); const rect=card.getBoundingClientRect(); await mutate('group-item-move',ids,{groupId:tab,beforeId:item.id,after:event.clientX>rect.x+rect.width/2}); } catch { notice('无法调整排序'); } };
  return card;
}
function selectItem(id, toggle = false, range = false) {
  if (range && anchor) { const a = visible.findIndex(x => x.id === anchor), b = visible.findIndex(x => x.id === id); if (a >= 0 && b >= 0) selection = new Set(visible.slice(Math.min(a, b), Math.max(a, b) + 1).map(x => x.id)); }
  else if (toggle) { if (selection.has(id)) selection.delete(id); else selection.add(id); anchor = id; }
  else { selection = new Set([id]); anchor = id; }
  if (!selection.size) selection.add(id);
  primary = selection.has(id) ? id : selection.values().next().value;
  $('#multi-count').textContent = selection.size > 1 ? '已选 ' + selection.size + ' 项' : ''; renderWindow();
}
function scrollToItem(id) {
  const i = visible.findIndex(x => x.id === id);
  if (i < 0) return;
  const { width, stride } = dimensions();
  const start = i * stride, end = start + width;
  let left = viewport.scrollLeft;
  if (start < left + 4) left = Math.max(0, start - 4);
  else if (end > left + viewport.clientWidth - 12) left = end - viewport.clientWidth + 16;
  cancelAnimationFrame(wheelFrame); wheelFrame = 0; wheelTarget = left; viewport.scrollTo({ left, behavior: reduced() ? 'auto' : 'smooth' }); renderWindow();
}
async function use(ids = [...selection], copyOnly = false, plain = false) {
  closeMenus(); if (!ids.length) return;
  const wanted=new Set(ids), ordered=visible.filter(x=>wanted.has(x.id)).map(x=>x.id);
  const request = previewRequest;
  const previewOpen = () => $('#preview-dialog').open && previewRequest === request;
  const showError = message => {
    if (previewOpen()) {
      $('#preview-status').textContent = '';
      $('#preview-error').textContent = message;
    } else notice(message);
  };
  if (previewOpen()) $('#preview-status').textContent = '';
  try {
    const result = await window.clips.use(ordered.length===wanted.size ? ordered : ids, copyOnly, plain);
    if (!result.ok) showError(result.error);
    else if (copyOnly) {
      const message = ids.length > 1 ? `已复制 ${ids.length} 项` : '已复制';
      if (previewOpen()) {
        $('#preview-error').textContent = '';
        $('#preview-status').textContent = message;
      } else notice(message);
    } else closeDialogs();
  } catch (error) { showError(errorText(error)); }
}
function openPreview(mode = 'view', id = primary) {
  const item = mode === 'new' ? null : state.items.find(x => x.id === id); if (!item && mode !== 'new') return;
  closeMenus(); previewId = mode === 'new' ? null : id; previewMode = mode;
  $('#preview-kind').replaceChildren(icon(item?.kind || 'text')); $('#preview-heading').textContent = mode === 'new' ? '新建文本片段' : mode === 'view' ? '快速预览' : mode === 'rename' ? '重命名片段' : '编辑片段';
  $('#item-title').value = item?.title || ''; $('#item-text').value = item?.text || ''; $('#preview-error').textContent = ''; $('#preview-status').textContent = '';
  const readOnly = mode === 'view'; $('#item-text').readOnly = readOnly || mode === 'rename'; $('#item-title').readOnly = readOnly;
  $('#item-text').hidden = item?.kind === 'image'; $('#preview-image-wrap').hidden = item?.kind !== 'image';
  const request=++previewRequest, image = $('#preview-image');
  $('#image-tools').hidden=item?.kind!=='image'; image.onload = image.onerror = null; image.removeAttribute('src');
  const needsBody=item&&item.kind!=='image'&&item.textLength>item.text.length;
  $('#preview-save').disabled=$('#preview-edit').disabled=!!needsBody;
  $('#item-text').disabled=!!needsBody;
  if(needsBody){
    $('#item-text').value='';$('#preview-error').textContent='正在读取正文…';
    window.clips.text(id).then(result=>{
      if(request!==previewRequest||previewId!==id)return;
      if(!result.ok){$('#preview-error').textContent=result.error;return;}
      $('#item-text').value=result.text;$('#preview-error').textContent='';
      $('#item-text').disabled=false;
      $('#preview-save').disabled=$('#preview-edit').disabled=false;
    }).catch(error=>{if(request===previewRequest)$('#preview-error').textContent=errorText(error);});
  }
  if (item?.kind === 'image') {
    const showError = message => { if (request === previewRequest) $('#preview-error').textContent = message; };
    image.alt = titleFor(item);
    window.clips.image(id, false).then(result => {
      if (request !== previewRequest) return;
      if (!result.ok) { showError(result.error); return; }
      image.onload = fitImage;
      image.onerror = () => showError('无法读取图片');
      image.src = result.dataUrl;
    }).catch(error => showError(errorText(error)));
  }
  $('#preview-save').hidden = readOnly; $('#preview-edit').hidden = !readOnly; $('#preview-copy').hidden = $('#preview-paste').hidden = !readOnly;
  $('#preview-meta').textContent = item ? [
    isMac() ? originLabel(item) : sourceName(item.source),
    relativeTime(item.updated),
    item.kind === 'image'
      ? `${item.width} × ${item.height} · ${Math.ceil(item.bytes / 1024)} KiB`
      : `${(item.textLength ?? item.text.length).toLocaleString()} 字符` + (item.hasFormatting ? ' · 保留原始格式' : ''),
  ].filter(Boolean).join(' · ') : isMac() ? '' : '保存后会出现在剪贴板历史中';
  if (!$('#preview-dialog').open) $('#preview-dialog').showModal();
  if (mode === 'rename' || mode === 'new' || item?.kind === 'image') $('#item-title').focus(); else $('#item-text').focus();
}
function setImageScale(value, point) {
  const img=$('#preview-image'), host=$('#preview-image-wrap');if(!img.naturalWidth)return;
  const old=imageScale;imageScale=Math.max(.01,Math.min(4,value));
  const x=point?.x??host.clientWidth/2,y=point?.y??host.clientHeight/2;
  const left=(host.scrollLeft+x)*imageScale/old-x,top=(host.scrollTop+y)*imageScale/old-y;
  img.style.width=img.naturalWidth*imageScale+'px';img.style.height=img.naturalHeight*imageScale+'px';
  $('#image-scale').textContent=Math.round(imageScale*100)+'%';$('#image-zoom').value=Math.round(imageScale*100);host.scrollLeft=left;host.scrollTop=top;
}
function fitImage(){const img=$('#preview-image'),host=$('#preview-image-wrap');setImageScale(Math.min(host.clientWidth/img.naturalWidth,host.clientHeight/img.naturalHeight,1));host.scrollLeft=host.scrollTop=0;}
async function rotateImage(rotation){
  if(imageWorking)return;imageWorking=true;const id=previewId,request=previewRequest;
  $('#image-left').disabled=$('#image-right').disabled=true;
  try{const result=await window.clips.rotateImage(id,rotation);if(!result.ok){if(previewId===id)$('#preview-error').textContent=result.error;else notice(result.error);}else{receive(result.state);if(previewId===id&&previewRequest===request&&$('#preview-dialog').open)openPreview('view',id);notice(`图片已旋转，可按 ${shortcutLabel('Ctrl+Z')} 撤销`);}}
  catch(error){if(previewRequest===request)$('#preview-error').textContent=errorText(error);else notice(errorText(error));}
  finally{imageWorking=false;$('#image-left').disabled=$('#image-right').disabled=false;}
}
$('#image-fit').onclick=fitImage;$('#image-actual').onclick=()=>setImageScale(1);$('#image-in').onclick=()=>setImageScale(imageScale*1.25);$('#image-out').onclick=()=>setImageScale(imageScale/1.25);$('#image-zoom').oninput=event=>setImageScale(Number(event.target.value)/100);
$('#image-left').onclick=()=>rotateImage(270);$('#image-right').onclick=()=>rotateImage(90);
$('#image-export').onclick = async event => {
  const button = event.currentTarget, request = previewRequest;
  const showError = message => { if (previewRequest === request) $('#preview-error').textContent = message; else notice(message); };
  button.disabled = true;
  try {
    const result = await window.clips.exportImage(previewId);
    if (!result.ok) showError(result.error);
    else if (!result.canceled) notice('图片已导出');
  } catch (error) { showError(errorText(error)); }
  finally { button.disabled = false; }
};
const imageHost=$('#preview-image-wrap');
$('#preview-dialog').addEventListener('close',()=>{
  if($('#preview-dialog').open)return;
  previewRequest++;imagePan=null;const image=$('#preview-image');image.onload=image.onerror=null;image.removeAttribute('src');image.style.width=image.style.height='';
  $('#item-text').value='';imageHost.classList.remove('panning');
});
imageHost.addEventListener('wheel',event=>{if(!event.ctrlKey)return;event.preventDefault();const rect=imageHost.getBoundingClientRect();setImageScale(imageScale*Math.exp(-event.deltaY*.0015),{x:event.clientX-rect.left,y:event.clientY-rect.top});},{passive:false});
imageHost.onpointerdown=event=>{if(event.button!==0)return;imagePan={x:event.clientX,y:event.clientY,left:imageHost.scrollLeft,top:imageHost.scrollTop};imageHost.setPointerCapture(event.pointerId);imageHost.classList.add('panning');};
imageHost.onpointermove=event=>{if(!imagePan)return;imageHost.scrollLeft=imagePan.left+imagePan.x-event.clientX;imageHost.scrollTop=imagePan.top+imagePan.y-event.clientY;};
imageHost.onpointerup=imageHost.onpointercancel=()=>{imagePan=null;imageHost.classList.remove('panning');};
function openGroup(id = null) {
  const group = state.groups.find(g => g.id === id); groupEdit = group?.id || null; groupColor = group?.color || palette[state.groups.length % palette.length];
  $('#group-heading').textContent = group ? '编辑分组' : '新建分组'; $('#group-name').value = group?.name || ''; $('#group-error').textContent = ''; renderColors(); $('#group-dialog').showModal(); $('#group-name').focus();
}
function renderColors(focus = false) {
  const host = $('#group-colors');
  host.replaceChildren(...palette.map((color, index) => { const chosen = color === groupColor; const b = node('button', chosen ? 'chosen' : ''); b.type = 'button'; b.tabIndex = chosen ? 0 : -1; b.style.setProperty('--pin-color', color); b.setAttribute('role', 'radio'); b.setAttribute('aria-checked', String(chosen)); b.setAttribute('aria-label', ['珊瑚红', '琥珀黄', '薄荷绿', '天空蓝', '薰衣草', '玫瑰粉'][index]); b.onclick = () => { groupColor = color; renderColors(true); }; return b; }));
  if (focus) host.querySelector('.chosen')?.focus();
}
function contextMenu(event, id) {
  event.preventDefault(); event.stopPropagation(); if (!selection.has(id)) selectItem(id);
  const trigger = event.target.closest('button') || cards.get(id) || viewport;
  menu.replaceChildren();
  const entry = (...args) => menu.append(menuItem(...args));
  entry('paste', selection.size > 1 ? '粘贴选中内容' : '粘贴', () => use(), 'Enter'); entry('copy', '复制', () => use([...selection], true), 'Ctrl+C');
  if ([...selection].every(i => state.items.find(x => x.id === i)?.kind !== 'image')) entry('text', '粘贴为纯文本', () => use([...selection], false, true), 'Shift+Enter');
  if (selection.size === 1) { entry('eye', '快速预览', () => openPreview('view', id), 'Space'); entry('edit', '编辑内容', () => openPreview('edit', id), 'Ctrl+E'); entry('text', '重命名', () => openPreview('rename', id), 'Ctrl+R'); }
  entry('paste', '加入顺序粘贴队列', () => stackAction('add'), 'Ctrl+Shift+S');
  if (selection.size === 1) entry('history', '在历史中显示', () => jumpHistory(id), 'Ctrl+G');
  menu.append(node('hr')); entry('star', '收藏 / 取消收藏', () => mutate('star', [...selection]));
  if (state.groups.length) { menu.append(node('div', 'menu-label', '加入 / 移出分组')); for (const group of state.groups) { const checked = [...selection].every(i => state.items.find(x => x.id === i)?.groups.includes(group.id)); entry(checked ? 'check' : 'plus', group.name, () => mutate('group-toggle', [...selection], group.id)); } }
  menu.append(node('hr')); entry('trash', '删除选中内容', () => mutate('delete', [...selection]), 'Delete', true);
  const rect = trigger.getBoundingClientRect(), pointer = event.clientX || event.clientY;
  showMenu(trigger, pointer ? event.clientX : rect.left, pointer ? event.clientY : rect.bottom);
}
async function stackAction(action) {
  const ids = visible.filter(x => selection.has(x.id)).map(x => x.id);
  try {
    const result = await window.clips.stack(action, ids);
    if (!result.ok) notice(result.error);
    else if (action === 'add') notice('已加入顺序粘贴队列');
    else if (action === 'copy' && isMac()) notice('已复制，请在目标应用按 ⌘V 粘贴');
  } catch (error) { notice(errorText(error)); }
}
function resetFilters() {
  $('#kind-filter').value = 'all';
  $('#days-filter').value = '0';
  $('#source-filter').value = '';
}
function jumpHistory(id=primary) { $('#search').value=''; resetFilters(); switchTab('all'); if(state.items.some(x=>x.id===id)) { selectItem(id); scrollToItem(id); viewport.focus(); } }
async function openSettings() {
  let snapshot;
  try { snapshot = await window.clips.state(); receive(snapshot); }
  catch (error) { notice(errorText(error)); }
  const startup = $('#setting-startup');
  const { startupSupported, startupMoved, startupError } = snapshot?.status || {};
  if (isMac()) {
    startup.closest('label').hidden = !!startupMoved;
    $('#startup-moved').hidden = !startupMoved;
    $('#startup-action').value = '';
    $('#settings-heading').tabIndex = -1;
    $('#settings-heading').autofocus = true;
    $('#startup-label').textContent = '登录 macOS 时启动';
    $('#startup-hint').textContent = startupError || (startupSupported
      ? '登录后驻留菜单栏，不弹出面板'
      : '请将 ClipShelf 拖入「应用程序」，从那里打开后再启用');
    $('#setting-ignored-apps').hidden = true;
    $('#setting-ignored-apps-label').hidden = true;
    $('#setting-shortcut').replaceChildren(...['Cmd+Shift+V', 'Cmd+Option+V', 'Option+V'].map(keys => new Option(shortcutLabel(keys), keys)));
  }
  startup.checked = startup.defaultChecked = !!snapshot?.settings.openAtLogin;
  startup.disabled = !startupSupported || !!startupError || !!startupMoved;
  const s = state.settings; $('#setting-theme').value = s.theme; $('#setting-shortcut').value = s.shortcut; $('#setting-retention').value = s.retentionDays;
  $('#setting-separator').value = ({ '\n': 'line', '\n\n': 'paragraph', ' ': 'space', '\t': 'tab' })[s.separator] || 'line';
  $('#setting-blur').checked = s.hideOnBlur; $('#setting-motion').checked = s.reduceMotion; $('#setting-compact').checked = s.compact; $('#settings-error').textContent = '';
  $('#setting-images').checked = s.captureImages; $('#setting-plain').checked = s.alwaysPlainText; $('#setting-confidential').checked = s.ignoreConfidential; $('#setting-ignored-apps').value = (s.ignoredApps || []).join('\n');
  $('#settings-dialog').showModal();
  $('.settings-body').scrollTop = 0;
}
function confirmAction(title, description, action) {
  const dialog = $('#confirm-dialog'), button = $('#accept-confirm');
  $('#confirm-title').textContent = title;
  $('#confirm-description').textContent = description;
  const accept = async () => {
    if (button.disabled) return;
    button.disabled = true;
    try { await action(); if (button.onclick === accept) dialog.close(); }
    finally { button.disabled = false; }
  };
  button.onclick = accept;
  dialog.showModal();
}
function setFiltersOpen(open) {
  $('#filters').hidden = !open;
  $('#filters-toggle').setAttribute('aria-expanded', String(open));
}
function toggleFilters() { setFiltersOpen($('#filters').hidden); render(); }
function go(delta, extend = false, edge = null) { if (!visible.length) return; const current = Math.max(0, visible.findIndex(x => x.id === primary)); const index = edge === 'first' ? 0 : edge === 'last' ? visible.length - 1 : Math.max(0, Math.min(visible.length - 1, current + delta)); selectItem(visible[index].id, false, extend); viewport.focus({ preventScroll: true }); scrollToItem(primary); }
$('#search').oninput = () => { primary = anchor = pendingSelection = null; selection.clear(); resetScroll(); render(); };
$('#clear-search').onclick = () => { $('#search').value = ''; resetScroll(); render(); $('#search').focus(); };
$('#stack-add').onclick = () => stackAction('add');
$('#import-image').onclick = async () => {
  const button = $('#import-image'); if (button.disabled) return;
  button.disabled = true; closeMenus();
  try {
    const result = await window.clips.importImage();
    if (!result.ok) notice(result.error);
    else if (!result.canceled) {
      if (result.state) receive(result.state);
      jumpHistory(result.id); notice(`图片已导入，可用 ${shortcutLabel('Ctrl+Z')} 撤销`);
    }
  } catch { notice('导入失败，请稍后重试'); }
  finally { button.disabled = false; }
};
for(const action of ['next','copy','reverse','clear']) $('#stack-'+action).onclick = () => stackAction(action);
$('#hide').onclick = () => window.clips.hide();
function setPasteAccess(enabled) {
  $('#manual-paste').hidden = enabled;
  $('#stack-next').hidden = !enabled;
  $('#stack-copy').classList.toggle('primary', !enabled);
  $('#stack-copy').title = enabled ? '' : '复制并移出队列，再到目标应用按 ⌘V';
}
window.addEventListener('focus', async () => {
  if (!isMac()) return;
  try {
    const result = await window.clips.pasteAccess();
    if (result.ok) setPasteAccess(result.autoPaste);
  } catch (error) { notice(errorText(error)); }
});
$('#restart-paste').onclick = () => {
  const queueHint = state.stack?.length ? '当前顺序粘贴队列将清空。' : '';
  confirmAction('重启 ClipShelf？', '保存历史记录后重新读取辅助功能权限。' + queueHint, async () => {
    try {
      const result = await window.clips.reloadPasteAccess();
      if (!result.ok) notice(result.error);
      else if (result.autoPaste) { setPasteAccess(true); notice('自动粘贴已开启'); }
    } catch (error) { notice(errorText(error)); }
  });
};
$('#paste-settings').onclick = async () => {
  try {
    const result = await window.clips.pasteSettings();
    if (!result.ok) notice(result.error);
    else setPasteAccess(result.autoPaste);
  } catch (error) { notice(errorText(error)); }
};
$('#about').onclick = $('#about-settings').onclick = () => {
  if (isMac()) {
    aboutSession++;
    updateVersion = undefined;
    const button = $('#update-action');
    button.textContent = '检查更新';
    $('#update-status').textContent = button.disabled ? '正在等待上次操作完成…' : '';
  }
  $('#about-version').textContent = isMac()
    ? (state.status.version ? `版本 ${state.status.version}` : '')
    : `ClipShelf ${state.status.version || ''} · 本地剪贴板 · ${state.status.events ? 'Windows 事件采集' : '轮询采集'}`;
  $('#about-dialog').showModal();
};
let updateVersion, aboutSession = 0;
const macInstallHint = '下载后请退出 ClipShelf，打开 DMG，将 ClipShelf 拖入「应用程序」并选择「替换」。';
$('#update-action').onclick = async event => {
  const button = event.currentTarget;
  const status = $('#update-status');
  const session = aboutSession;
  let version = updateVersion, message;
  button.disabled = true;
  try {
    if (!version) {
      status.textContent = '正在检查更新…';
      ({ version } = await window.clips.checkUpdate());
      if (!version) message = '当前已是最新版本。';
      else if (isMac()) message = `发现新版本 ${version}（Apple Silicon）。${macInstallHint}`;
      else message = `发现 ${version}。安装时 ClipShelf 将退出，完成后自动打开。`;
    } else if (isMac()) {
      await window.clips.downloadUpdate(version);
      version = undefined;
      message = '已在浏览器中打开下载链接。' + macInstallHint;
    } else {
      message = '正在下载并验证更新，完成后将退出并安装…';
      status.textContent = message;
      await window.clips.installUpdate(version);
    }
  } catch (error) {
    message = typeof error === 'string' ? error : '更新失败，请稍后重试。';
    version = undefined;
  } finally {
    // 后端一次只处理一个更新请求。重新打开「关于」后只解锁按钮，不沿用上次结果。
    updateVersion = session === aboutSession ? version : undefined;
    status.textContent = session === aboutSession ? message : '';
    button.textContent = updateVersion ? (isMac() ? '下载 DMG' : '安装更新') : '检查更新';
    button.disabled = false;
    const dialog = $('#about-dialog');
    if (dialog.open && !dialog.contains(document.activeElement)) button.focus();
  }
};
function openPauseDurationMenu(trigger) {
  menu.replaceChildren();
  for (const [minutes, label] of [[5, '暂停 5 分钟'], [15, '暂停 15 分钟'], [60, '暂停 1 小时'], [0, '暂停，直到手动恢复']]) {
    const button = node('button', '', label);
    button.setAttribute('role', 'menuitem'); button.tabIndex = -1;
    button.onclick = () => { closeMenus(); mutate('pause', null, minutes); };
    menu.append(button);
  }
  const rect = trigger.getBoundingClientRect();
  showMenu(trigger, rect.left, rect.bottom + 4);
}
$('#pause-duration').onclick = event => openPauseDurationMenu(event.currentTarget);
$('#pause').onclick = () => mutate('pause'); $('#undo').onclick = () => mutate('undo');
$('#add-group').onclick = () => openGroup(); $('#edit-group').onclick = () => openGroup(tab); $('#new-item').onclick = () => openPreview('new'); $('#settings').onclick = openSettings;
$('#compact').onclick = () => mutate('settings', null, { compact: !state.settings.compact });
$('#pin-shelf').onclick = () => mutate('settings', null, { hideOnBlur: !state.settings.hideOnBlur });
$('#shelf-more').onclick = event => {
  const trigger = event.currentTarget;
  if (menuTrigger === trigger && !menu.hidden) {
    closeMenus();
    return;
  }
  menu.replaceChildren(
    menuItem('filter', '搜索筛选', () => toggleFilters()),
    menuItem('edit', '新建文本', () => openPreview('new'), 'Ctrl+N'),
    menuItem('image', '导入本地图片', () => $('#import-image').click(), 'Ctrl+O'),
    menuItem('paste', '加入顺序粘贴队列', () => $('#stack-add').click(), 'Ctrl+Shift+S'),
    menuItem('grid', state.settings.compact ? '切换为标准模式' : '切换为紧凑模式', () => $('#compact').click()),
    menuItem(state.paused ? 'play' : 'pause', state.paused ? '继续记录' : '暂停记录', () => mutate('pause'), 'Ctrl+T'),
    ...(state.paused ? [] : [menuItem('history', '定时暂停…', () => openPauseDurationMenu(trigger))]),
    menuItem('settings', '偏好设置', () => openSettings(), 'Ctrl+,'),
    node('hr'),
    menuItem('trash', '清理历史', () => $('#clear').click(), '', true),
    menuItem('close', '收起面板', () => $('#hide').click(), 'Esc'),
  );
  const rect = trigger.getBoundingClientRect();
  showMenu(trigger, rect.left, rect.bottom + 4);
};
$('#filters-toggle').onclick = toggleFilters;
for (const selector of ['#kind-filter', '#days-filter', '#source-filter']) $(selector).onchange = () => { resetScroll(); render(); };
$('#reset-filters').onclick = () => { resetFilters(); resetScroll(); render(); };
$('#clear').onclick = () => confirmAction('清理历史记录？', `收藏和分组中的内容会保留。操作后可用 ${shortcutLabel('Ctrl+Z')} 撤销。`, () => mutate('clear'));
$('#remove-group').onclick = () => confirmAction('删除这个分组？', '分组里的内容仍保留在剪贴板历史中。', async () => { const r = await mutate('group-delete', tab); if (r.ok) switchTab('all'); });
$('#group-form').onsubmit = async event => {
  event.preventDefault();
  const result = await mutate(groupEdit ? 'group-edit' : 'group-add', groupEdit, { name: $('#group-name').value, color: groupColor }, true);
  if (!result.ok) { $('#group-error').textContent = result.error; return; }
  $('#group-dialog').close();
  if (isMac()) (viewport.hidden ? $('#search') : viewport).focus({ preventScroll: true });
};
$('#preview-edit').onclick = () => openPreview('edit', previewId);
$('#preview-copy').onclick = () => use([previewId], true); $('#preview-paste').onclick = () => use([previewId]);
$('#preview-form').onsubmit = async event => { event.preventDefault(); if($('#preview-save').disabled)return; const result = await mutate(previewId ? 'edit' : 'create', previewId, { text: $('#item-text').value, title: $('#item-title').value }, true); if (result.ok) { $('#preview-dialog').close(); notice('已保存'); } else $('#preview-error').textContent = result.error; };
$('#settings-form').onsubmit = async event => {
  event.preventDefault();
  const startup = $('#setting-startup'), action = $('#startup-action').value;
  const settings = {
    theme: $('#setting-theme').value, shortcut: $('#setting-shortcut').value,
    retentionDays: Number($('#setting-retention').value),
    separator: ({ line: '\n', paragraph: '\n\n', space: ' ', tab: '\t' })[$('#setting-separator').value],
    hideOnBlur: $('#setting-blur').checked, reduceMotion: $('#setting-motion').checked,
    compact: $('#setting-compact').checked, captureImages: $('#setting-images').checked,
    alwaysPlainText: $('#setting-plain').checked, ignoreConfidential: $('#setting-confidential').checked,
    ignoredApps: $('#setting-ignored-apps').value.split('\n').map(x => x.trim()).filter(Boolean)
  };
  if (!$('#startup-moved').hidden && action) settings.openAtLogin = action === 'replace';
  else if (!startup.disabled && startup.checked !== startup.defaultChecked) settings.openAtLogin = startup.checked;
  const result = await mutate('settings', null, settings, true);
  if (result.ok) $('#settings-dialog').close();
  else $('#settings-error').textContent = result.error;
};
for (const b of document.querySelectorAll('.close-dialog')) b.onclick = () => b.closest('dialog').close();
for (const dialog of document.querySelectorAll('dialog')) {
  dialog.addEventListener('click', event => { if (event.target === dialog) { const r = dialog.getBoundingClientRect(); if (event.clientX < r.left || event.clientX > r.right || event.clientY < r.top || event.clientY > r.bottom) dialog.close(); } });
  dialog.addEventListener('close', () => {
    if (document.activeElement === document.body && !document.querySelector('dialog[open]')) (viewport.hidden ? $('#search') : viewport).focus({ preventScroll: true });
  });
}
viewport.addEventListener('scroll', () => { lastScroll = performance.now(); renderWindow(); }, { passive: true });
viewport.addEventListener('wheel', event => {
  if (Math.abs(event.deltaX) >= Math.abs(event.deltaY) || event.shiftKey) return;
  event.preventDefault(); if (!wheelFrame) wheelTarget = viewport.scrollLeft;
  const scale = event.deltaMode === 1 ? 20 : event.deltaMode === 2 ? viewport.clientWidth : 1;
  wheelTarget = Math.max(0, Math.min(viewport.scrollWidth - viewport.clientWidth, wheelTarget + event.deltaY * scale));
  if (reduced()) { viewport.scrollLeft = wheelTarget; return; }
  const tick = () => { const delta = wheelTarget - viewport.scrollLeft; if (Math.abs(delta) <= 1) { viewport.scrollLeft = wheelTarget; wheelFrame = 0; return; } const before = viewport.scrollLeft; viewport.scrollLeft += delta * .24; if (viewport.scrollLeft === before) { viewport.scrollLeft = wheelTarget; wheelFrame = 0; return; } wheelFrame = requestAnimationFrame(tick); };
  if (!wheelFrame) wheelFrame = requestAnimationFrame(tick);
}, { passive: false });
new ResizeObserver(() => { $('#tabs').setAttribute('aria-orientation', 'horizontal'); document.documentElement.classList.toggle('compact', state.settings.compact || innerHeight < (isMac() ? 290 : 345)); renderWindow(); }).observe(viewport);
$('#resize-handle').addEventListener('pointerdown', event => {
  const startY = event.screenY, startHeight = window.outerHeight; const handle = event.currentTarget; handle.setPointerCapture(event.pointerId);
  handle.onpointermove = move => window.clips.resize(startHeight + startY - move.screenY);
  handle.onpointerup = end => { window.clips.resize(startHeight + startY - end.screenY, true); handle.releasePointerCapture(end.pointerId); handle.onpointermove = null; handle.onpointerup = null; };
});
document.addEventListener('pointerdown', event => {
  if (!menu.contains(event.target) && !(menuTrigger?.id === 'shelf-more' && menuTrigger.contains(event.target))) closeMenus(false);
});
menu.addEventListener('keydown', event => {
  event.stopPropagation();
  const key = event.key;
  if (key === 'Tab') { closeMenus(); return; }
  if (key === 'Escape') { event.preventDefault(); closeMenus(); return; }
  if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(key)) return;
  event.preventDefault();
  const items = [...menu.querySelectorAll('[role=menuitem]')];
  const index = items.indexOf(document.activeElement);
  const next = key === 'Home' ? 0 : key === 'End' ? items.length - 1 : (index + (key === 'ArrowDown' ? 1 : items.length - 1)) % items.length;
  items[next]?.focus();
});
$('#tabs').addEventListener('keydown', event => {
  const key = event.key;
  const vertical = event.currentTarget.getAttribute('aria-orientation') === 'vertical';
  if (event.ctrlKey || event.metaKey || event.altKey || event.isComposing) return;
  if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(key) && !(vertical && ['ArrowUp', 'ArrowDown'].includes(key))) return;
  event.preventDefault();
  const tabs = [...event.currentTarget.querySelectorAll('[role=tab]')];
  const index = tabs.indexOf(document.activeElement);
  const next = key === 'Home' ? 0 : key === 'End' ? tabs.length - 1 : (index + (key === 'ArrowRight' || key === 'ArrowDown' ? 1 : tabs.length - 1)) % tabs.length;
  if (tabs[next]) switchTab(tabs[next].dataset.tab);
});
$('#group-colors').addEventListener('keydown', event => {
  const key = event.key;
  if (!['ArrowRight', 'ArrowDown', 'ArrowLeft', 'ArrowUp'].includes(key)) return;
  event.preventDefault();
  const direction = key === 'ArrowRight' || key === 'ArrowDown' ? 1 : palette.length - 1;
  groupColor = palette[(palette.indexOf(groupColor) + direction) % palette.length];
  renderColors(true);
});
document.addEventListener('keydown', event => {
  const editing = /INPUT|TEXTAREA|SELECT/.test(event.target.tagName);
  if (event.defaultPrevented) return;
  if (event.isComposing || event.keyCode === 229 || event.key === 'Process') {
    if (!editing && !document.querySelector('dialog[open]')) $('#search').focus();
    return;
  }
  if (event.key === primaryModifier()) document.documentElement.classList.add('show-numbers');
  const ctrl = isMac() ? event.metaKey : event.ctrlKey;
  const dialog = document.querySelector('dialog[open]');
  if(dialog?.id==='preview-dialog'&&previewMode==='view'&&state.items.find(x=>x.id===previewId)?.kind==='image'&&ctrl) { if(event.key.toLowerCase()==='s'){event.preventDefault();$('#image-export').click();return;} if(event.key.toLowerCase()==='z'){event.preventDefault();const id=previewId;void mutate('undo').then(result=>{if(result.ok&&previewId===id&&$('#preview-dialog').open)openPreview('view',id);});return;} }
  if (dialog) { if (ctrl && event.key === 'Enter' && dialog.id === 'preview-dialog' && previewMode !== 'view') { event.preventDefault(); $('#preview-form').requestSubmit(); } return; }
  const key = event.key.toLowerCase(), fromSearch = event.target.id === 'search';
  const inCards = viewport.contains(event.target) && !event.target.closest('button');
  if (key === 'escape') { event.preventDefault(); if (!menu.hidden) closeMenus(); else if ($('#search').value) { $('#search').value = ''; resetScroll(); render(); } else if (!$('#filters').hidden) { setFiltersOpen(false); render(); } else window.clips.hide(); return; }
  if (ctrl && ['f', 'k'].includes(key)) { event.preventDefault(); if (key === 'f' && document.activeElement === $('#search')) toggleFilters(); $('#search').focus(); $('#search').select(); return; }
  const digit = /^[1-9]$/.test(key) ? key : event.shiftKey ? /^Digit([1-9])$/.exec(event.code)?.[1] : null;
  if (ctrl && digit) { event.preventDefault(); const item = visible[Number(digit) - 1]; if (item && !event.repeat) use([item.id], false, event.shiftKey); return; }
  if (ctrl && event.shiftKey && key === 's') { event.preventDefault(); stackAction('add'); return; }
  if (ctrl && key === 'g' && primary) { event.preventDefault(); jumpHistory(); return; }
  if (ctrl && key === ',') { event.preventDefault(); openSettings(); return; }
  if (ctrl && key === 'n') { event.preventDefault(); event.shiftKey ? openGroup() : openPreview('new'); return; }
  if (ctrl && key === 'o') { event.preventDefault(); $('#import-image').click(); return; }
  if (ctrl && key === 't') { event.preventDefault(); mutate('pause'); return; }
  if (ctrl && !editing && ['arrowright', 'arrowleft'].includes(key)) { event.preventDefault(); const tabs = ['all', 'star', ...state.groups.map(g => g.id)], index = tabs.indexOf(tab); switchTab(tabs[(index + (key === 'arrowright' ? 1 : tabs.length - 1)) % tabs.length]); return; }
  if (ctrl && key === 'z' && !editing) { event.preventDefault(); mutate('undo'); return; }
  if (ctrl && key === 'a' && !editing) { event.preventDefault(); selection = new Set(visible.map(x => x.id)); render(); return; }
  if (ctrl && key === 'c' && !editing) { event.preventDefault(); use([...selection], true); return; }
  if (isMac() && ctrl && key === 'd' && !editing && selection.size) { event.preventDefault(); if (!event.repeat) mutate('star', [...selection]); return; }
  if (ctrl && ['e', 'r'].includes(key) && primary) { event.preventDefault(); openPreview(key === 'e' ? 'edit' : 'rename'); return; }
  if (fromSearch && primary && !ctrl && !event.altKey && ['arrowup', 'arrowdown'].includes(key)) {
    event.preventDefault(); viewport.focus({ preventScroll: true }); scrollToItem(primary); return;
  }
  if (key === 'enter' && (inCards || (fromSearch && !ctrl && !event.altKey)) && primary) { event.preventDefault(); if (!event.repeat) use(fromSearch ? [primary] : [...selection], false, event.shiftKey); return; }
  if (inCards && ['arrowright', 'arrowleft', 'arrowdown', 'arrowup', 'home', 'end'].includes(key)) {
    event.preventDefault(); go(key === 'arrowright' || key === 'arrowdown' ? 1 : -1, event.shiftKey, key === 'home' ? 'first' : key === 'end' ? 'last' : null); return;
  }
  if (editing) return;
  if (inCards && primary && (key === 'contextmenu' || event.shiftKey && key === 'f10')) { contextMenu(event, primary); return; }
  if (key === ' ') { if (inCards) { event.preventDefault(); openPreview(); } return; }
  if (inCards && (key === 'delete' || isMac() && key === 'backspace') && selection.size) { event.preventDefault(); if (!event.repeat) mutate('delete', [...selection]); return; }
  if ((inCards || event.target === document.body) && !event.ctrlKey && !event.metaKey && !event.altKey && event.key.length === 1) { $('#search').focus(); $('#search').value += event.key; $('#search').oninput(); event.preventDefault(); }
});
document.addEventListener('keyup', event => { if (event.key === primaryModifier()) document.documentElement.classList.remove('show-numbers'); });
window.addEventListener('blur', () => document.documentElement.classList.remove('show-numbers'));
window.clips.onState(receive);
window.clips.onShow(options => {
  setPasteAccess(options?.autoPaste !== false);
  closeMenus();
  if (!options?.preserve) {
    closeDialogs();
    $('#search').value = '';
    resetFilters(); setFiltersOpen(false);
    tab = 'all';
    selection.clear();
    primary = anchor = null;
    resetScroll();
  }
  render();
  if (state.status.error) notice(state.status.error);
  if (!document.querySelector('dialog[open]')) (viewport.hidden ? $('#search') : viewport).focus({ preventScroll: true });
});
window.clips.onVisible(()=>animateShelf(true));
window.clips.onHide(() => { closeMenus(); animateShelf(false); });
window.clips.onSuspend(()=>{closeDialogs();cancelAnimationFrame(renderFrame);cancelAnimationFrame(wheelFrame);wheelFrame=0;$('#shell').style.opacity='0';animation?.cancel();});
window.clips.onNotice(notice);
for (const e of document.querySelectorAll('[data-icon]')) e.replaceChildren(icon(e.dataset.icon, e.classList.contains('empty-icon') ? 39 : 18));
window.clips.state().then(receive).catch(error => notice(errorText(error)));
