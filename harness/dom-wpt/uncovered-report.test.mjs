import { test } from 'node:test';
import assert from 'node:assert/strict';
import { uncoveredReport, markdownReport } from './uncovered-report.mjs';

test('reports exact per-engine variants without claiming execution', () => {
  const rows = [
    { source:'dom/example.any.js', variant:'ignored', url:'/dom/example.any.worker.html', type:'testharness', metadata:[], support:{browserEnv:'unsupported', npm:'unsupported', chrome:'reviewed'} },
    { source:'dom/example.html', url:'/dom/example.html', type:'reftest', metadata:[], support:{browserEnv:'unsupported', npm:'unsupported', chrome:'unsupported'} },
  ];
  const cohorts = [{ path:rows[0].source, reason:'Worker host not reviewed.', support:{browserEnv:'unreviewed', npm:'unsupported', chrome:'unreviewed'} }];
  const report = uncoveredReport(rows, cohorts, () => true);
  assert.equal(report.records.length, 5);
  assert.deepEqual(report.records.filter(r => r.source === rows[0].source).map(r => r.engine), ['browserEnv', 'npm']);
  assert.ok(report.records.some(r => r.reasons.includes('Worker host not reviewed.')));
  assert.ok(report.records.some(r => r.category === 'unsupported-test-type'));
  assert.match(markdownReport(report), /plan, not a test result/);
});
