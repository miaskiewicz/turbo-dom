import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { plan, readCohorts } from './battery-plan.mjs';

test('plan preserves variants and refuses workers, queries and non-testharness files', () => {
  const files = [
    { path: 'dom/a.any.js', type: 'testharness', variants: [{url:'/dom/a.any.html',metadata:[]},{url:'/dom/a.any.worker.html',metadata:[]},{url:'/dom/a.any.html?q=1',metadata:[]}] },
    { path: 'dom/b.html', type: 'reftest', variants: [{url:'/dom/b.html',metadata:[]}] },
  ];
  const cohorts = [{ path: 'dom/a.any.js', support: { npm:'reviewed', browserEnv:'unsupported', chrome:'reviewed' }, reason:'fixture' }];
  const rows = plan(files, cohorts);
  assert.deepEqual(rows.map(x => x.support.npm), ['reviewed', 'unsupported', 'unsupported', 'unsupported']);
  assert.equal(rows[0].support.browserEnv, 'unsupported');
});
test('invalid cohort support fails closed', () => {
  assert.throws(() => plan([], [{path:'dom/a', support:{ npm:'yes', browserEnv:'unsupported', chrome:'unsupported'}, reason:'bad'}]));
});

test('conflicting cohort reviews are denied; exact variants need explicit review', () => {
  const file = {path:'dom/a.any.js',type:'testharness',variants:[{url:'/dom/a.any.html',metadata:[]}]};
  const good = {path:file.path,support:{npm:'reviewed',browserEnv:'unsupported',chrome:'reviewed'},reason:'reviewed'};
  const deny = {path:file.path,support:{npm:'unsupported',browserEnv:'unsupported',chrome:'reviewed'},reason:'not reviewed'};
  assert.equal(plan([file],[good,deny])[0].support.npm,'unsupported');
  deny.variants=[{url:'/dom/a.any.html',support:{npm:'reviewed',browserEnv:'unsupported',chrome:'reviewed'},reason:'window reviewed'}];
  assert.equal(plan([file],[good,deny])[0].support.npm,'reviewed');
});

test('loads cross-spec reviews without mixing their paths into DOM', async () => {
  const dir=mkdtempSync(join(tmpdir(),'wpt-cohorts-'));
  try {
    writeFileSync(join(dir,'fixture.mjs'),`export const CASES=[{path:'dom/a'}]; export const CROSS_SPEC_CASES=[{path:'css/selectors/b'}];`);
    assert.deepEqual((await readCohorts(dir)).map(row=>row.path), ['dom/a','css/selectors/b']);
  } finally { rmSync(dir,{recursive:true,force:true}); }
});

test('unreviewed duplicate is no opinion but explicit unsafe still vetoes', () => {
  const file={path:'dom/a.html',type:'testharness',variants:[{url:'/dom/a.html',metadata:[]}]};
  const good={path:file.path,support:{npm:'reviewed',browserEnv:'unreviewed',chrome:'reviewed'},reason:'audited'};
  const neutral={path:file.path,support:{npm:'unreviewed',browserEnv:'unreviewed',chrome:'unreviewed'},reason:'not audited'};
  assert.equal(plan([file],[good,neutral])[0].support.npm,'reviewed');
  assert.equal(plan([file],[good,neutral])[0].support.browserEnv,'unsupported');
  neutral.support.npm='unsupported';
  assert.equal(plan([file],[good,neutral])[0].support.npm,'unsupported');
});

test('an unreviewed exact variant leaves the source review intact', () => {
  const file={path:'dom/a.any.js',type:'testharness',variants:[{url:'/dom/a.any.html',metadata:[]}]};
  const row={path:file.path,support:{npm:'reviewed',browserEnv:'unreviewed',chrome:'reviewed'},reason:'source',variants:[{url:'/dom/a.any.html',support:{npm:'unreviewed',browserEnv:'unreviewed',chrome:'unsupported'},reason:'variant'}]};
  const support=plan([file],[row])[0].support;
  assert.equal(support.npm,'reviewed'); assert.equal(support.chrome,'unsupported');
});
