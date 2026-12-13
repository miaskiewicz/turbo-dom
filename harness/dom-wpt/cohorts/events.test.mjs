import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CASES } from './events.mjs';

test('event and abort inventory is unique and explicit for each engine', () => {
  assert.ok(CASES.length > 150);
  assert.equal(new Set(CASES.map(item => item.path)).size, CASES.length);
  for (const item of CASES) {
    assert.match(item.path, /^dom\/(events|abort)\//);
    assert.ok(item.reason);
    for (const engine of ['npm', 'browserEnv', 'chrome']) {
      assert.ok(['reviewed', 'unsupported'].includes(item.support[engine]), item.path);
    }
  }
});

test('unmodeled generated and frame tests never become reviewed', () => {
  const find = path => CASES.find(item => item.path === path);
  for (const path of ['dom/abort/event.any.js', 'dom/abort/reason-constructor.html',
    'dom/events/EventListener-addEventListener.sub.window.js']) {
    assert.ok(find(path), path);
    assert.deepEqual(Object.values(find(path).support), ['unsupported', 'unsupported', 'unsupported']);
  }
  assert.deepEqual(find('dom/events/CustomEvent.html').support,
    { npm: 'unsupported', browserEnv: 'reviewed', chrome: 'reviewed' });
  assert.equal(find('dom/events/Event-cancelBubble.html').support.browserEnv, 'unsupported');
});
