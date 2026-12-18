import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { SOURCE, HELPER, CASES, isReviewedHelper } from './opaque-unsupported-helper.mjs';
import { RANGE_CLASSIC_CASES } from './range-classic.mjs';

test('only the exact fixture and helper blobs bypass host checks', {skip:!process.env.WPT_TEST_ROOT}, () => {
  const root=process.env.WPT_TEST_ROOT,source=readFileSync(join(root,SOURCE),'utf8'),helper=readFileSync(join(root,HELPER),'utf8');
  assert.equal(isReviewedHelper(SOURCE,source,HELPER,helper),true);
  assert.equal(isReviewedHelper(SOURCE,source+' ',HELPER,helper),false);
  assert.equal(isReviewedHelper(SOURCE,source,HELPER,helper+' '),false);
  assert.equal(isReviewedHelper(SOURCE,source,HELPER,helper,`/${SOURCE}?variant`),false);
  assert.equal(isReviewedHelper('dom/other.html',source,HELPER,helper),false);
  assert.equal(isReviewedHelper(SOURCE,source,'html/other.js',helper),false);
  assert.ok(RANGE_CLASSIC_CASES.includes(SOURCE));
  assert.deepEqual(CASES[0].support,{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'});
});

test('each worker rejects changed fixture bytes before execution', {skip:!process.env.WPT_TEST_ROOT}, async () => {
  const { mkdtempSync, mkdirSync, writeFileSync, rmSync }=await import('node:fs');
  const { tmpdir }=await import('node:os');
  const { spawnSync }=await import('node:child_process');
  const { createHash }=await import('node:crypto');
  const { fileURLToPath }=await import('node:url');
  const root=mkdtempSync(join(tmpdir(),'wpt-opaque-pinned-'));
  try {
    mkdirSync(join(root,'dom/ranges/tentative'),{recursive:true});mkdirSync(join(root,'html/resources'),{recursive:true});mkdirSync(join(root,'resources'),{recursive:true});
    writeFileSync(join(root,'resources/testharness.js'),readFileSync(join(process.env.WPT_TEST_ROOT,'resources/testharness.js')));
    writeFileSync(join(root,'resources/testharnessreport.js'),readFileSync(join(process.env.WPT_TEST_ROOT,'resources/testharnessreport.js')));
    writeFileSync(join(root,SOURCE),readFileSync(join(process.env.WPT_TEST_ROOT,SOURCE),'utf8')+' ');
    writeFileSync(join(root,HELPER),readFileSync(join(process.env.WPT_TEST_ROOT,HELPER)));
    const run=(name,args)=>spawnSync(process.execPath,[fileURLToPath(new URL(`../${name}`,import.meta.url)),...args],{encoding:'utf8'});
    const hashes=()=>JSON.stringify(Object.fromEntries([SOURCE,HELPER,'resources/testharness.js','resources/testharnessreport.js'].map(file=>[file,createHash('sha256').update(readFileSync(join(root,file))).digest('hex')])));
    const npm=run('worker.mjs',[root,SOURCE,hashes()]);assert.notEqual(npm.status,0);assert.match(npm.stderr,/unreviewed fixture/);
    const native=run('ranges-classic-worker.mjs',[root,SOURCE,'unused']);assert.equal(JSON.parse(native.stdout).outcome,'unsupported');
    const chrome=run('chrome-worker.mjs',[root,SOURCE,'unused','/tmp',hashes()]);assert.notEqual(chrome.status,0);assert.match(chrome.stderr,/unreviewed fixture or helper/);
    writeFileSync(join(root,SOURCE),readFileSync(join(process.env.WPT_TEST_ROOT,SOURCE)));
    writeFileSync(join(root,HELPER),readFileSync(join(process.env.WPT_TEST_ROOT,HELPER),'utf8')+' ');
    const npmHelper=run('worker.mjs',[root,SOURCE,hashes()]);assert.notEqual(npmHelper.status,0);assert.match(npmHelper.stderr,/unreviewed helper/);
    const nativeHelper=run('ranges-classic-worker.mjs',[root,SOURCE,'unused']);assert.equal(JSON.parse(nativeHelper.stdout).outcome,'unsupported');
    const chromeHelper=run('chrome-worker.mjs',[root,SOURCE,'unused','/tmp',hashes()]);assert.notEqual(chromeHelper.status,0);assert.match(chromeHelper.stderr,/unreviewed fixture or helper/);
  } finally {rmSync(root,{recursive:true,force:true});}
});
