import {SAME_REALM_COLLECTION_SOURCES} from './npm-collection-same-realm.mjs';
import {NODE_SAME_REALM_SOURCES} from './node-same-realm-program.mjs';
import {SAME_REALM_TREEWALKER_SOURCES} from './npm-treewalker-same-realm.mjs';
import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { NODE_NPM_AUTHORED_BLOBS, NODE_NPM_AUTHORED_HELPERS, CASES } from './cohorts/nodes-npm-authored.mjs';
import { plan } from './battery-plan.mjs';
import { dispatch } from './dispatch.mjs';
import { reviewed } from './nodes-npm-authored-worker.mjs';

test('npm authored sources route only the reviewed standard variant',()=>{
  for (const row of CASES) {
    const [normal,query] = plan([{path:row.path,type:'testharness',variants:[{url:`/${row.path}`},{url:`/${row.path}?v=1`}]}],[row]);
    assert.equal(dispatch(normal,'npm',{}).script,row.path==='dom/nodes/MutationObserver-takeRecords.html'?'take-records-npm-worker.mjs':(Object.hasOwn(SAME_REALM_TREEWALKER_SOURCES,row.path)||Object.hasOwn(NODE_SAME_REALM_SOURCES,row.path)||Object.hasOwn(SAME_REALM_COLLECTION_SOURCES,row.path))?'npm-event-same-realm-worker.mjs':'nodes-npm-authored-worker.mjs');
    assert.equal(dispatch(query,'npm',{}),null);
    assert.match(NODE_NPM_AUTHORED_BLOBS[row.path],/^[0-9a-f]{64}$/);
  }
});
test('npm authored source and harness checks fail closed',()=>{
  const root=mkdtempSync(join(tmpdir(),'npm-authored-review-'));
  try {
    writeFileSync(join(root,'other.html'),'fixture');
    assert.equal(reviewed(root,'other.html'),false);
    assert.equal(reviewed(root,Object.keys(NODE_NPM_AUTHORED_BLOBS)[0]),false);
  } finally { rmSync(root,{recursive:true,force:true}); }
});

test('pinned source and harness admit, and either mutation is rejected', {skip:!process.env.TURBO_DOM_WPT_DIR},()=>{
  const sourceRoot=process.env.TURBO_DOM_WPT_DIR, root=mkdtempSync(join(tmpdir(),'npm-authored-pin-'));
  const file='dom/nodes/Element-nextElementSibling.html';
  try {
    mkdirSync(dirname(join(root,file)),{recursive:true});mkdirSync(join(root,'resources'),{recursive:true});
    for (const name of [file,'resources/testharness.js','resources/testharnessreport.js']) copyFileSync(join(sourceRoot,name),join(root,name));
    assert.equal(reviewed(root,file),true);
    writeFileSync(join(root,file),'changed');assert.equal(reviewed(root,file),false);
    copyFileSync(join(sourceRoot,file),join(root,file));writeFileSync(join(root,'resources/testharness.js'),'changed');
    assert.equal(reviewed(root,file),false);
  } finally { rmSync(root,{recursive:true,force:true}); }
});

test('reviewed helper bytes are required and checked', {skip:!process.env.TURBO_DOM_WPT_DIR},()=>{
  const sourceRoot=process.env.TURBO_DOM_WPT_DIR, root=mkdtempSync(join(tmpdir(),'npm-helper-pin-'));
  const file='dom/nodes/Element-remove.html',helper=NODE_NPM_AUTHORED_HELPERS[file].path;
  try {
    mkdirSync(join(root,'dom/nodes'),{recursive:true});mkdirSync(join(root,'resources'),{recursive:true});
    for (const name of [file,helper,'resources/testharness.js','resources/testharnessreport.js']) copyFileSync(join(sourceRoot,name),join(root,name));
    assert.equal(reviewed(root,file),true);
    writeFileSync(join(root,helper),'changed');assert.equal(reviewed(root,file),false);
  } finally { rmSync(root,{recursive:true,force:true}); }
});


test('each pinned helper is required for multi-helper fixtures', {skip:!process.env.TURBO_DOM_WPT_DIR},()=>{
  const sourceRoot=process.env.TURBO_DOM_WPT_DIR, root=mkdtempSync(join(tmpdir(),'npm-multi-helper-pin-'));
  const file='dom/nodes/Document-createAttribute.html', helpers=NODE_NPM_AUTHORED_HELPERS[file];
  try {
    mkdirSync(join(root,'dom/nodes'),{recursive:true});mkdirSync(join(root,'resources'),{recursive:true});
    for (const name of [file,...helpers.map(helper=>helper.path),'resources/testharness.js','resources/testharnessreport.js']) copyFileSync(join(sourceRoot,name),join(root,name));
    assert.equal(reviewed(root,file),true);
    for (const helper of helpers) {
      writeFileSync(join(root,helper.path),'changed');assert.equal(reviewed(root,file),false);
      copyFileSync(join(sourceRoot,helper.path),join(root,helper.path));
    }
  } finally { rmSync(root,{recursive:true,force:true}); }
});

test('npm name validation fixture is pinned for report suppression', () => {
  assert.equal(NODE_NPM_AUTHORED_BLOBS['dom/nodes/name-validation.html'], 'aed845c7d41d7bc2ac11a1a4aa0dc7f9e30f160ece39533d3a1ff7768ad65627');
});
