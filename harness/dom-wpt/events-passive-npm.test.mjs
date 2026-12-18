import test from 'node:test';
import assert from 'node:assert/strict';
import { passivePlan, SOURCE } from './events-passive-npm.mjs';
const variant = `/${SOURCE.replace(/\.js$/, '.html')}`;
test('admits only the pinned passive Window source', {skip:!process.env.WPT_ROOT}, () => {
  assert.equal(passivePlan(process.env.WPT_ROOT,SOURCE,variant).file,SOURCE);
  assert.throws(() => passivePlan(process.env.WPT_ROOT,SOURCE,variant+'?wrong'));
  assert.throws(() => passivePlan(process.env.WPT_ROOT,'dom/events/Event-isTrusted.any.js','/dom/events/Event-isTrusted.any.html'));
});

test('unreviewed pending source cannot enter the adapter', async () => {
  const { executePassive } = await import('./events-passive-npm.mjs');
  const harness = `function setup() {} function add_result_callback() {} function add_completion_callback() {} function async_test() {} function done() {}`;
  const fake = () => ({ globalKeys:['Event'], window:{ Event:class Event {}, dispatchEvent() {} }, reset() {} });
  await assert.rejects(executePassive({file:SOURCE,source:'async_test(() => {});',harness},fake), /unreviewed passive execution plan/);
});
