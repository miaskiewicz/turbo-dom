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

test('dedicated worker needs exact Chrome variant approval', async () => {
  const { CASES } = await import('./cohorts/dedicated-workers.mjs');
  const path = 'dom/events/Event-constructors.any.js';
  const files = [{ path, type: 'testharness', variants: [
    { url: '/dom/events/Event-constructors.any.worker.html' },
    { url: '/dom/events/Event-constructors.any.worker.html?x=1' },
    { url: '/dom/events/Event-constructors.any.serviceworker.html' },
  ] }];
  const rows = plan(files, CASES);
  assert.deepEqual(rows.map(row => row.support.chrome), ['reviewed', 'unsupported', 'unsupported']);
  assert.deepEqual(rows.map(row => row.support.browserEnv), ['unsupported', 'unsupported', 'unsupported']);
  assert.deepEqual(rows.map(row => row.support.npm), ['unsupported', 'unsupported', 'unsupported']);
  const broad = [{ path, reason: 'source only', support: { npm:'reviewed', browserEnv:'reviewed', chrome:'reviewed' } }];
  assert.equal(plan(files, broad)[0].support.chrome, 'unsupported');
});

test('known adapted native hosts are counted separately', async () => {
  const { provisionalHost } = await import('./battery-plan.mjs');
  assert.equal(provisionalHost('browserEnv',{script:'frame-realm-document.mjs'}),'staged-frame');
  assert.equal(provisionalHost('browserEnv',{script:'ranges-classic-worker.mjs'}),'preparsed-classic-document');
  assert.equal(provisionalHost('browserEnv',{script:'browser-env-async.mjs'}),'virtual-clock');
  assert.equal(provisionalHost('browserEnv',{script:'abort-any-window.mjs'}),'virtual-clock');
  assert.equal(provisionalHost('npm',{script:'observable-async-npm.mjs'}),'virtual-clock');
  assert.equal(provisionalHost('chrome',{script:'frame-realm-document.mjs'}),null);
  assert.equal(provisionalHost('browserEnv',{script:'nodes-document-worker.mjs'}),null);
});

test('all checked-in cohort modules load as cohorts', async () => {
  const directory = new URL('./cohorts', import.meta.url).pathname;
  const rows = await readCohorts(directory);
  assert.ok(rows.some(row => row.path === 'dom/ranges/Range-collapse.html'));
});


test('source-scoped adapted hosts stay provisional in planner counts', async () => {
  const { provisionalHost } = await import('./battery-plan.mjs');
  for (const file of [
    'dom/nodes/DOMImplementation-createHTMLDocument.html',
  ]) assert.equal(provisionalHost('npm', {script:'nodes-npm-authored-worker.mjs',args:[file]}), 'preparsed-classic-document', file);
  assert.equal(provisionalHost('npm', {script:'npm-event-same-realm-worker.mjs',args:['dom/nodes/Document-createTreeWalker.html']}), 'node-main-realm-treewalker');
  for(const file of ['dom/nodes/Node-insertBefore.html','dom/nodes/Node-replaceChild.html','dom/nodes/Element-classlist.html'])assert.equal(provisionalHost('npm',{script:'npm-event-same-realm-worker.mjs',args:[file]}),'node-main-realm-node-scripts');
  for (const engine of ['npm','browserEnv']) assert.equal(provisionalHost(engine, {script:'nodes-document-worker.mjs',args:['dom/nodes/DOMImplementation-createDocument.html']}), 'guarded-createdocument-generation');
  for (const file of ['dom/nodes/case.html', 'dom/nodes/DOMImplementation-createHTMLDocument.html', 'dom/events/Event-subclasses-constructors.html'])
    assert.equal(provisionalHost('browserEnv', {script:'nodes-document-worker.mjs',args:[file]}), 'preparsed-classic-document', file);
  assert.equal(provisionalHost('npm', {script:'nodes-npm-authored-worker.mjs',args:['dom/nodes/Node-baseURI.html']}), 'npm-authored-split-vm-topology');
  assert.equal(provisionalHost('chrome', {script:'chrome-worker.mjs',args:['dom/nodes/Element-classlist.html']}), null);
});


test('common selection uses identical variants and all-host preflight', async () => {
  const { commonSelection } = await import('./battery-plan.mjs');
  const support = {npm:'reviewed', browserEnv:'reviewed', chrome:'reviewed'};
  const rows = [
    {source:'dom/a.html',url:'/dom/a.html',type:'testharness',support},
    {source:'dom/b.html',url:'/dom/b.html',type:'testharness',support},
    {source:'dom/c.html',url:'/dom/c.html',type:'testharness',support:{...support,npm:'unsupported'}},
  ];
  const route = (row, engine) => ({script:engine === 'npm' && row.source === 'dom/a.html' ? 'npm-window-event-worker.mjs' : 'worker.mjs',args:[row.source]});
  const checks = rows.flatMap(row => ['npm','browserEnv','chrome'].map(engine => ({source:row.source,variant:row.url,engine,status:row.source === 'dom/b.html' && engine === 'browserEnv' ? 'unsupported' : 'ready'})));
  const common = commonSelection(rows,route,checks);
  assert.deepEqual(common.map(row => row.url), ['/dom/a.html','/dom/b.html']);
  assert.equal(common[0].provisional.npm, 'split-window');
  assert.equal(common[1].preflight.browserEnv, 'unsupported');
  assert.equal(common.filter(row => Object.values(row.preflight).every(status => status === 'ready')).length, 1);
});

test('all existing range load routes identify the synthetic lifecycle host', async () => {
  const {provisionalHost}=await import('./battery-plan.mjs');
  const {RANGE_LOAD_CASES}=await import('./range-load-evidence.mjs');
  for(const file of RANGE_LOAD_CASES) for(const engine of ['npm','browserEnv'])
    assert.equal(provisionalHost(engine,{script:engine==='npm'?'worker.mjs':'ranges-load-worker.mjs',args:[file]}),'synthetic-range-load');
  assert.equal(provisionalHost('chrome',{script:'chrome-worker.mjs',args:[RANGE_LOAD_CASES[0]]}),null);
});
