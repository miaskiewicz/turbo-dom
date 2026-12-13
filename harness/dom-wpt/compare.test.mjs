import { test } from 'node:test';
import assert from 'node:assert/strict';
import { compare } from './compare.mjs';

function pair() {
  const base = { file: 'dom/test.html', hash: 'abc', resources: { 'resources/testharness.js': 'def' }, outcome: 'complete', results: [{ name: 'one', status: 0 }, { name: 'two', status: 0 }] };
  return [{ revision: 'r', engine: 'npm runtime', reports: [structuredClone(base)] }, { revision: 'r', engine: 'Chrome 158', reports: [structuredClone(base)] }];
}
test('matches exact cases and isolates cross-realm adapter failures', () => {
  const [a, b] = pair();
  a.reports[0].results[1] = { name: 'two', status: 1, message: 'expected instance of function' };
  assert.deepEqual(compare(a, b).map(x => x.status), ['pass', 'adapter-confounded']);
});
test('rejects mismatched, incomplete and failing Chrome controls', () => {
  for (const mutate of [
    (a, b) => { a.reports[0].results.pop(); },
    (a, b) => { a.reports[0].results[1].name = 'one'; },
    (a, b) => { b.reports[0].results[0].status = 1; },
    (a, b) => { a.reports[0].results[0].status = 2; },
    (a, b) => { a.reports[0].resources['resources/testharness.js'] = 'changed'; },
    (a, b) => { a.reports[0].outcome = 'harness-error'; },
  ]) { const [a, b] = pair(); mutate(a, b); assert.throws(() => compare(a, b)); }
});
