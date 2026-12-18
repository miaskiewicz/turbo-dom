import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, mkdtempSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { createEnvironment } from '../../../src/runtime/index.mjs';
import { npmSrcSentinel, nativeSrcEvidence, SRC_SENTINEL } from './src-element-sentinel.mjs';
import { makeGeneratedProbe } from '../browser-env-generated.mjs';

test('npm srcElement probe rejects missing listener, swallowed assertion and setup errors', {skip:!process.env.WPT_ROOT}, () => {
  const harness=readFileSync(join(process.env.WPT_ROOT,'resources/testharness.js'),'utf8');
  assert.equal(npmSrcSentinel(harness),true);
  for(const mode of ['no-dispatch','setup-throws']) {
    const create=html=>{const env=createEnvironment(html),original=env.document.createElement.bind(env.document);env.document.createElement=(...args)=>{if(mode==='setup-throws')throw Error('setup failed');const node=original(...args);node.dispatchEvent=()=>true;return node};return env};
    assert.equal(npmSrcSentinel(harness,create),false,mode);
  }
  assert.equal(npmSrcSentinel(harness+'\nassert_unreached=()=>{}'),false);
});

test('native srcElement probe rejects missing listener, swallowed assertion and setup errors', {skip:!process.env.WPT_ROOT || !process.env.WPT_PARITY_PROBE}, () => {
  const harness=readFileSync(join(process.env.WPT_ROOT,'resources/testharness.js'),'utf8'),dir=mkdtempSync(join(tmpdir(),'wpt-src-guard-'));
  try {for(const [mode,inject,valid] of [['normal','',true],['no-dispatch','Element.prototype.dispatchEvent=function(){return true}',false],['swallowed','globalThis.assert_unreached=()=>{}',false],['setup-throws','document.createElement=()=>{throw Error("setup failed")}',false]]){
    const path=join(dir,mode+'.js');writeFileSync(path,makeGeneratedProbe([harness+'\n'+inject,SRC_SENTINEL]));const run=spawnSync(process.env.WPT_PARITY_PROBE,[path],{encoding:'utf8',timeout:12000});assert.equal(run.status,0,run.stderr);assert.equal(nativeSrcEvidence(JSON.parse(run.stdout)),valid,mode);
  }} finally {rmSync(dir,{recursive:true,force:true});}
});
