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

test('preflight rejections stay in the uncovered report', () => {
  const row = { source:'dom/a.html', url:'/dom/a.html', type:'testharness', metadata:[], support:{browserEnv:'reviewed', npm:'reviewed', chrome:'reviewed'} };
  const report = uncoveredReport([row], [], (_row, engine) => engine === 'browserEnv' ? {status:'unsupported', reason:'frame required'} : {status:'ready'});
  assert.equal(report.records.length, 1);
  assert.equal(report.records[0].category, 'preflight-unsupported');
  assert.ok(report.records[0].reasons.includes('frame required'));
});

test('runtime inventory counts failures as covered and missing cases as unrun', async () => {
  const { applyRuntimeReports } = await import('./uncovered-report.mjs');
  const { WPT_REVISION } = await import('./official-manifest.mjs');
  const rows = [{ source:'dom/a.html', url:'/dom/a.html', type:'testharness', metadata:[] }];
  const item = { file:'dom/a.html', variant:'/dom/a.html', type:'testharness', outcome:'complete', complete:{status:0}, resources:{'dom/a.html':'a'.repeat(64), 'resources/testharness.js':'b'.repeat(64)}, results:[{name:'a', status:1}] };
  const make = (engine, reports) => ({ engine, scope:'dom', revision:WPT_REVISION, implementation:'abc', sourceState:{dirty:false}, binaryHashes:{}, reports });
  const report = applyRuntimeReports({records:[]}, rows, {browserEnv:make('browserEnv',[item]), npm:make('npm',[]), chrome:make('chrome',[item])});
  assert.equal(report.records.length, 1);
  assert.equal(report.records[0].category, 'runtime-not-run');
  assert.equal(report.records[0].engine, 'npm');
  const noHash = { ...item, resources:{} };
  const missingHash = applyRuntimeReports({records:[]}, rows, {browserEnv:make('browserEnv',[noHash]), npm:make('npm',[item]), chrome:make('chrome',[item])});
  assert.equal(missingHash.records[0].category, 'runtime-incomplete');
  const duplicateNames = { ...item, results:[{name:'a', status:0}, {name:'a', status:1}] };
  const invalid = applyRuntimeReports({records:[]}, rows, {browserEnv:make('browserEnv',[duplicateNames]), npm:make('npm',[item]), chrome:make('chrome',[item])});
  assert.equal(invalid.records[0].category, 'runtime-incomplete');
  assert.throws(() => applyRuntimeReports({records:[]}, rows, {browserEnv:make('browserEnv',[item,item]), npm:make('npm',[]), chrome:make('chrome',[item])}), /duplicate/);
  assert.throws(() => applyRuntimeReports({records:[]}, rows, {browserEnv:make('browserEnv',[item]), npm:{...make('npm',[]), implementation:'different'}, chrome:make('chrome',[item])}), /different implementations/);
});
