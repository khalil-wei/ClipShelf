(function (root) {
  const kinds = ['text', 'link', 'code', 'color', 'image'];
  const palette = ['#f06464', '#eda841', '#69b987', '#629fe7', '#ad83da', '#d88bb7'];
  function classify(text) {
    const value = text.trim();
    if (/^https?:\/\/\S+$/i.test(value)) { try { new URL(value); return 'link'; } catch {} }
    if (/^#(?:[a-f\d]{3}|[a-f\d]{6}|[a-f\d]{8})$/i.test(value)) return 'color';
    if (/(?:^|\n)\s*(?:const |let |function |import |export |class |def |SELECT |public |<\w+[^>]*>)/.test(value) || /[{};]\s*\n.*[{};=]/.test(value)) return 'code';
    return 'text';
  }
  function titleFor(item) {
    if (item.title) return item.title;
    if (item.kind === 'image') return `图片 ${item.width} × ${item.height}`;
    if (item.kind === 'link') { try { return new URL(item.text.trim()).hostname.replace(/^www\./, ''); } catch {} }
    return item.text.trim().split('\n').find(x => x.trim())?.trim().slice(0, 100) || '未命名片段';
  }
  function queryItems(items, { tab = 'all', query = '', kind = 'all', days = 0, source = '', now = Date.now(), order = [], matches = null } = {}) {
    const words = query.trim().toLocaleLowerCase().split(/\s+/).filter(Boolean);
    const result = items.filter(x => (tab === 'all' || tab === 'star' && x.starred || x.groups.includes(tab)) &&
      (kind === 'all' || x.kind === kind) && (!days || x.updated >= now - days * 86400000) &&
      (!source || x.source === source) && (!matches || matches.has(x.id)) &&
      words.every(w => `${x.text}\n${x.title || ''}\n${x.source || ''}`.toLocaleLowerCase().includes(w)));
    if (order.length && tab !== 'all' && tab !== 'star') { const rank = new Map(order.map((id, i) => [id, i])); result.sort((a, b) => (rank.get(a.id) ?? Infinity) - (rank.get(b.id) ?? Infinity)); }
    // Stable sorting keeps history and custom pinboard order within each priority.
    if (matches) {
      const priority = hit => hit.priority ?? hit;
      result.sort((a, b) => priority(matches.get(a.id)) - priority(matches.get(b.id)));
    }
    return result;
  }
  function relativeTime(time, now = Date.now()) {
    const mins = Math.max(0, Math.floor((now - time) / 60000));
    return mins < 1 ? '刚刚' : mins < 60 ? `${mins} 分钟前` : mins < 1440 ? `${Math.floor(mins / 60)} 小时前` : `${Math.floor(mins / 1440)} 天前`;
  }
  function emptyState({ tab, filtered, pending, paused, status, settings }) {
    if (pending) return { heading: '正在搜索…', detail: '' };
    if (filtered) return { heading: '没有匹配的内容', detail: '试试其他关键词或清除筛选。' };
    if (tab !== 'all') return { heading: '这里还没有内容', detail: tab === 'star' ? '点按卡片上的星标即可收藏。' : '将卡片拖到分组，或通过卡片菜单加入。' };
    if (status.platform === 'macos') {
      if (paused) return { heading: '记录已暂停', detail: '点按「继续记录」后，再复制内容。' };
      if (status.capturePermissionDenied) return { heading: '无法访问剪贴板', detail: '在系统设置中允许 ClipShelf 访问剪贴板，然后重新复制。' };
      if (status.captureBlocked) return { heading: '已暂停采集', detail: '当前无法确认来源，已按应用排除规则跳过记录。' };
    }
    return {
      heading: '剪贴板还没有记录',
      detail: settings.captureImages ? '复制文字或图片后，内容会显示在这里。' : '复制文字后，内容会显示在这里。',
      showShortcuts: status.platform !== 'macos' || !!status.shortcut,
    };
  }
  const model = { kinds, palette, classify, titleFor, queryItems, relativeTime, emptyState };
  if (typeof module !== 'undefined' && module.exports) module.exports = model;
  else root.ClipModel = model;
})(typeof window !== 'undefined' ? window : globalThis);
