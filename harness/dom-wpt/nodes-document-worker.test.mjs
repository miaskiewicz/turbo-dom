import { test } from 'node:test';
import { createHash } from 'node:crypto';
import assert from 'node:assert/strict';
import { chmodSync, mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { CASES } from './cohorts/nodes.mjs';
import { NODE_CORE_DOCUMENT_CASES } from './cohorts/nodes-core-document.mjs';
import { NODE_MOVE_BEFORE_CASES } from './cohorts/nodes-move-before.mjs';
import { CLASS_DOCUMENT_CASES } from './cohorts/class-document.mjs';
import { LISTS_DOCUMENT_CASES } from './cohorts/lists-extra.mjs';
import { OBSERVER_DOCUMENT_CASES } from './cohorts/observer-overlap.mjs';
import { NATIVE_NODE_EXTRA } from './cohorts/native-node-extra.mjs';
import { INERT_IMAGE_SOURCE } from './cohorts/inert-image-node.mjs';
import { NODE_DOCUMENT_CASES, SELECTOR_NODE_DOCUMENT_CASES, makeDocumentProbe } from './nodes-document-worker.mjs';
import { CASES as SELECTOR_CASES } from './cohorts/selectors.mjs';
import { dispatch } from './dispatch.mjs';

const worker = fileURLToPath(new URL('./nodes-document-worker.mjs', import.meta.url));
const file = 'dom/nodes/Node-childNodes-cache.html';
function expected(root) { return JSON.stringify(Object.fromEntries([file,'resources/testharness.js'].map(name => [name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')]))); }
function fixture(html, fn) {
  const root = mkdtempSync(join(tmpdir(), 'wpt-node-document-'));
  try {
    mkdirSync(join(root, 'resources'));
    mkdirSync(join(root, 'dom/nodes'), { recursive: true });
    writeFileSync(join(root, 'resources/testharness.js'), 'function harnessMarker() {}');
    writeFileSync(join(root, file), html);
    const probe = join(root, 'probe');
    writeFileSync(probe, `#!/usr/bin/env node
const fs=require('node:fs');
if (!fs.readFileSync(process.argv[3],'utf8').includes('id="target"'))process.exit(3);
if (!fs.readFileSync(process.argv[2],'utf8').includes('nodeFixture'))process.exit(4);
process.stdout.write(JSON.stringify({results:[{name:'fixture',status:0}],complete:{status:0}}));`);
    chmodSync(probe, 0o755);
    return fn(root, probe);
  } finally { rmSync(root, { recursive: true, force: true }); }
}

test('node document adapter supplies authored DOM and scripts', () => {
  fixture('<script src="/resources/testharness.js"></script><div id="target"></div><script>function nodeFixture() {}</script>', (root, probe) => {
    const run = spawnSync(process.execPath, [worker, root, file, probe, expected(root)], { encoding: 'utf8' });
    assert.equal(run.status, 0, run.stderr);
    assert.equal(JSON.parse(run.stdout).results[0].name, 'fixture');
  });
});

test('unreviewed or async fixture is reported unsupported', () => {
  fixture('<script src="/resources/testharness.js"></script><script>promise_test(async () => {});</script>', (root, probe) => {
    const asyncRun = spawnSync(process.execPath, [worker, root, file, probe, expected(root)], { encoding: 'utf8' });
    assert.equal(asyncRun.status, 0);
    assert.equal(JSON.parse(asyncRun.stdout).outcome, 'unsupported');
    const unreviewed = spawnSync(process.execPath, [worker, root, 'dom/nodes/Node-appendChild.html', probe], { encoding: 'utf8' });
    assert.equal(unreviewed.status, 0);
    assert.equal(JSON.parse(unreviewed.stdout).outcome, 'unsupported');
  });
});

test('node and attribute fixture selection covers authored and constructed DOM', () => {
  const reviewed = CASES.filter(row => row.support.browserEnv === 'reviewed' && row.path.endsWith('.html'));
  assert.ok(reviewed.length >= 35);
  assert.deepEqual(NODE_DOCUMENT_CASES, [...new Set([...NODE_CORE_DOCUMENT_CASES, ...NODE_MOVE_BEFORE_CASES, ...CLASS_DOCUMENT_CASES, ...LISTS_DOCUMENT_CASES, ...OBSERVER_DOCUMENT_CASES, ...NATIVE_NODE_EXTRA, INERT_IMAGE_SOURCE, ...reviewed.map(row => row.path), ...SELECTOR_NODE_DOCUMENT_CASES])]);
  for (const path of SELECTOR_NODE_DOCUMENT_CASES) {
    const selectorCase = SELECTOR_CASES.find(row => row.path === path);
    assert.equal(selectorCase?.support.browserEnv, 'reviewed', path);
    const route = dispatch({ source: path, url: '/' + path, support: selectorCase.support }, 'browserEnv', { probe: '/probe', documentProbe: '/doc' }, NODE_DOCUMENT_CASES);
    assert.equal(route?.script, 'nodes-document-worker.mjs', path);
  }
  assert.equal(SELECTOR_NODE_DOCUMENT_CASES.length, 16);
  assert.ok(NODE_DOCUMENT_CASES.includes('dom/nodes/ParentNode-querySelectors-exclusive.html'));
  assert.ok(NODE_DOCUMENT_CASES.includes('dom/nodes/DocumentFragment-querySelectorAll-after-modification.html'));
  for (const name of ['Document-adoptNode.html', 'Document-importNode.html', 'Element-removeAttribute.html', 'ChildNode-replaceWith.html']) {
    assert.ok(reviewed.some(row => row.path.endsWith('/' + name)), name);
  }
});


test('document probe forwards uncaught errors to the WPT harness', async () => {
  const vm = await import('node:vm');
  const fakeHarness = `
    let result, completion, single=false;
    globalThis.setup = options => { if (options.single_test) single=true; };
    globalThis.add_result_callback = fn => { result=fn; };
    globalThis.add_completion_callback = fn => { completion=fn; };
    globalThis.done = () => { if(single) result({name:'single',status:0}); completion([],{status:0}); };
    globalThis.Event = class { constructor(type){this.type=type} };
    globalThis.ErrorEvent = class extends Event { constructor(type,init){super(type);Object.assign(this,init)} };
    globalThis.dispatchEvent = e => { if(e.type==='error') { if(single) result({name:'single',status:1,message:e.message}); completion([],{status:single?0:1}); } };
  `;
  const run = async source => JSON.parse(await vm.runInNewContext(makeDocumentProbe([fakeHarness, source]), {}));
  assert.equal((await run('setup({single_test:true});')).results[0].status, 0);
  const singleError = await run('setup({single_test:true}); throw Error("bad");');
  assert.equal(singleError.outcome, 'harness-error');
  assert.deepEqual(singleError.results, []);
  assert.equal(singleError.partialResults[0].status, 1);
  assert.equal(singleError.complete, null);
  const error = await run('throw Error("bad");');
  assert.equal(error.outcome, 'harness-error');
  assert.equal(error.complete, null);
});


test('native document probe timeout is distinguished from other errors', async () => {
  const { documentProbeTimedOut } = await import('./nodes-document-worker.mjs');
  assert.equal(documentProbeTimedOut({error:{code:'ETIMEDOUT'}}), true);
  assert.equal(documentProbeTimedOut({error:{code:'ENOENT'}}), false);
  assert.equal(documentProbeTimedOut({status:1}), false);
});


test('native document probe can suppress report drawing for reviewed tests', () => {
  assert.match(makeDocumentProbe([], false), /explicit_done:true, output:false/);
  assert.match(makeDocumentProbe([]), /explicit_done:true, output:true/);
});


test('name validation suppression requires reviewed fixture bytes', async () => {
  const { validNameValidation } = await import('./nodes-document-worker.mjs');
  const file = 'dom/nodes/name-validation.html';
  assert.equal(validNameValidation(file, {[file]:'aed845c7d41d7bc2ac11a1a4aa0dc7f9e30f160ece39533d3a1ff7768ad65627'}), true);
  assert.equal(validNameValidation(file, {[file]:'wrong'}), false);
});


test('reviewed pre-harness script runs before callback setup', async () => {
  const vm = await import('node:vm');
  const harness = `globalThis.setup=()=>{};globalThis.add_result_callback=()=>{};globalThis.add_completion_callback=fn=>globalThis.complete=fn;globalThis.done=()=>complete([],{status:0});globalThis.Event=class{};globalThis.dispatchEvent=()=>{};`;
  const code = makeDocumentProbe(['globalThis.beforeHarness = 7;', harness, 'if(beforeHarness !== 7) throw Error("order");'], false, 1);
  const result = JSON.parse(await vm.runInNewContext(code, {}));
  assert.equal(result.complete.status, 0);
  const broken = makeDocumentProbe(['throw Error("bootstrap");', harness], false, 1);
  await assert.rejects(vm.runInNewContext(broken, {}), /bootstrap/);
});

test('doctype suppression requires reviewed fixture bytes', async () => {
  const { validCreateDoctype } = await import('./nodes-document-worker.mjs');
  const file = 'dom/nodes/DOMImplementation-createDocumentType.html';
  assert.equal(validCreateDoctype(file, {[file]:'291e775adc4ad5e93701c5f576ed4ce7eb71a434926dc4caddad4269e7f72a98'}), true);
  assert.equal(validCreateDoctype(file, {[file]:'wrong'}), false);
});


test('document creation suppression requires fixture and helper bytes', async () => {
  const { validCreateDocument } = await import('./cohorts/create-document.mjs');
  const file = 'dom/nodes/DOMImplementation-createDocument.html';
  const helper = 'dom/nodes/Document-createElementNS.js';
  const resources = {[file]:'fe6561433c7e7d748c2c5df2ffe2c07f52740158d931ebf9c1e9808f53813916', [helper]:'afe9bf9bc08be2a708b029c3b943375e6306a915616bfb97b9d79838f0ac9b80'};
  assert.equal(validCreateDocument(file, resources), true);
  assert.equal(validCreateDocument(file, {...resources, [file]:'wrong'}), false);
  assert.equal(validCreateDocument(file, {...resources, [helper]:'wrong'}), false);
});


test('nullable XPath fixture requires reviewed bytes', async () => {
  const { validXpathNullable } = await import('./nodes-document-worker.mjs');
  const file = 'dom/xpath-result-single-node-value-nullable.html';
  assert.equal(validXpathNullable(file, {[file]:'42825cc0f89e425517f75a4509ff88e843c1911d753adcd06f2bc013ba21a5ed'}), true);
  assert.equal(validXpathNullable(file, {[file]:'wrong'}), false);
});


test('tagName native probe fails closed before fixture if DOMParser is absent or not callable',{skip:!process.env.WPT_DOCUMENT_PROBE},async()=>{const {makeDocumentProbe}=await import('./nodes-document-worker.mjs');const {mkdtempSync,writeFileSync,rmSync}=await import('node:fs');const {spawnSync}=await import('node:child_process');const {tmpdir}=await import('node:os');const {join}=await import('node:path');const dir=mkdtempSync(join(tmpdir(),'wpt-tag-parser-'));try{const doc=join(dir,'fixture.html'),probe=join(dir,'probe.js');writeFileSync(doc,'<!doctype html><html><body></body></html>');for(const patch of ['delete globalThis.DOMParser;','globalThis.DOMParser=17;']){writeFileSync(probe,patch+makeDocumentProbe(["throw Error('fixture ran')"],true,0,false,true));const run=spawnSync(process.env.WPT_DOCUMENT_PROBE,[probe,doc],{encoding:'utf8',timeout:12000});assert.equal(run.status,0,run.stderr);const data=JSON.parse(run.stdout);assert.equal(data.outcome,'unsupported');assert.deepEqual(data.results,[]);}}finally{rmSync(dir,{recursive:true,force:true});}});

test('native cloneNode fixture requires its exact source', async () => {
  const {CLONE_NODE_SOURCE:file,CLONE_NODE_SHA256:hash,validCloneNodeResources} = await import('./cohorts/npm-clonenode.mjs');
  const resources={[file]:hash,'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa','resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae'};
  assert.equal(validCloneNodeResources(file, resources), true);
  for(const name of Object.keys(resources)) assert.equal(validCloneNodeResources(file, {...resources,[name]:'wrong'}), false);
  assert.equal(validCloneNodeResources(file, {...resources,extra:'wrong'}), false);
  assert.equal(validCloneNodeResources(file, {}), false);
});

test('native cloneNode rejects changed inputs even with refreshed preflight', {skip:!process.env.WPT_ROOT}, () => {
  const source='dom/nodes/Node-cloneNode.html', root=mkdtempSync(join(tmpdir(),'wpt-clone-tamper-'));
  try {
    mkdirSync(join(root,'dom/nodes'),{recursive:true});mkdirSync(join(root,'resources'));
    const names=[source,'resources/testharness.js','resources/testharnessreport.js'];
    for(const changed of names){
      for(const name of names){let bytes=readFileSync(join(process.env.WPT_ROOT,name));if(name===changed)bytes=Buffer.concat([bytes,Buffer.from('\n// changed')]);writeFileSync(join(root,name),bytes);}
      const hashes=Object.fromEntries(names.map(name=>[name,createHash('sha256').update(readFileSync(join(root,name))).digest('hex')]));
      const run=spawnSync(process.execPath,[worker,root,source,'/not-a-probe',JSON.stringify(hashes)],{encoding:'utf8'});
      assert.equal(run.status,0,run.stderr);assert.equal(JSON.parse(run.stdout).outcome,'unsupported',changed);
    }
  } finally {rmSync(root,{recursive:true,force:true});}
});

test('cloneNode is routed on all three hosts', async () => {
 const {readCohorts,plan}=await import('./battery-plan.mjs');const path='dom/nodes/Node-cloneNode.html';const cohorts=await readCohorts(fileURLToPath(new URL('./cohorts',import.meta.url)));const [row]=plan([{path,type:'testharness',variants:[{url:'/'+path}]}],cohorts);assert.deepEqual(row.support,{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'});assert.equal(dispatch(row,'browserEnv',{documentProbe:'probe'},NODE_DOCUMENT_CASES).script,'nodes-document-worker.mjs');
});
