const test = require('node:test');
const assert = require('node:assert/strict');
const { emptyState } = require('../rust/ui/view-model.js');

const view = (options = {}, status = {}) => emptyState({
  tab: 'all', settings: { captureImages: true }, ...options,
  status: { platform: 'macos', shortcut: 'Cmd+Shift+V', ...status },
});

test('empty history only suggests actions that are available', () => {
  assert.equal(view().showShortcuts, true);
  assert.equal(view({}, { shortcut: '' }).showShortcuts, false);
  assert.doesNotMatch(view({ settings: { captureImages: false } }).detail, /图片/);
  const paused = view({ paused: true });
  assert.match(paused.heading, /暂停/);
  assert.ok(!paused.showShortcuts);
  const denied = view({}, { capturePermissionDenied: true });
  assert.match(denied.detail, /系统设置/);
  assert.ok(!denied.showShortcuts);
});

test('search and collection empty states take precedence over capture status', () => {
  assert.match(view({ filtered: true, paused: true }).heading, /匹配/);
  assert.match(view({ pending: true, filtered: true }).heading, /搜索/);
  assert.match(view({ tab: 'star' }, { capturePermissionDenied: true }).detail, /收藏/);
});
