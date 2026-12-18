import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,mkdtempSync,writeFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {spawnSync} from 'node:child_process';
import {createEnvironment} from '../../../src/runtime/index.mjs';
import {INIT_GUARD_SOURCES,npmInitSentinel,initSentinel,validInitSentinel} from './init-event-sentinel.mjs';
import {makeDocumentProbe} from '../nodes-document-worker.mjs';

test('npm init guard rejects missing listeners, swallowed assertions, and setup errors',{skip:!process.env.WPT_ROOT},()=>{
 const harness=readFileSync(join(process.env.WPT_ROOT,'resources/testharness.js'),'utf8');
 for(const file of INIT_GUARD_SOURCES) {
  assert.equal(npmInitSentinel(file,harness),true,file);
  for(const mode of ['no-dispatch','setup-throws']) {
   const create=html=>{const env=createEnvironment(html),original=env.document.createElement.bind(env.document);env.document.createElement=(...args)=>{if(mode==='setup-throws')throw Error('setup failed');const node=original(...args);node.dispatchEvent=()=>true;return node};return env};
   assert.equal(npmInitSentinel(file,harness,create),false,mode);
  }
  assert.equal(npmInitSentinel(file,harness+'\nassert_unreached=()=>{}'),false,'swallowed');
 }
});

test('native init guard rejects missing listeners, swallowed assertions, and setup errors',{skip:!process.env.WPT_ROOT||!process.env.WPT_DOCUMENT_PROBE},()=>{
 const harness=readFileSync(join(process.env.WPT_ROOT,'resources/testharness.js'),'utf8'),dir=mkdtempSync(join(tmpdir(),'wpt-init-guard-'));
 try { const doc=join(dir,'doc.html');writeFileSync(doc,'<!doctype html><html><head></head><body></body></html>');
  for(const file of INIT_GUARD_SOURCES) for(const [mode,inject,valid] of [['normal','',true],['no-dispatch','Element.prototype.dispatchEvent=function(){return true}',false],['swallowed','globalThis.assert_unreached=()=>{}',false],['setup-throws','document.createElement=()=>{throw Error("setup failed")}',false]]){
   const probe=join(dir,'probe.js');writeFileSync(probe,makeDocumentProbe([harness+'\n'+inject,initSentinel(file)]));
   const run=spawnSync(process.env.WPT_DOCUMENT_PROBE,[probe,doc],{encoding:'utf8',timeout:12000});assert.equal(run.status,0,run.stderr);assert.equal(validInitSentinel(file,JSON.parse(run.stdout)),valid,`${file}: ${mode}`);
  }
 } finally {rmSync(dir,{recursive:true,force:true});}
});
