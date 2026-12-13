import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { framePlan, makeFrameProbe, SOURCE } from './frame-realm-document.mjs';

test('admits only the pinned blank-frame document', {skip:!process.env.WPT_ROOT},()=>{
  assert.equal(framePlan(process.env.WPT_ROOT,SOURCE,`/${SOURCE}`).file,SOURCE);
  assert.throws(()=>framePlan(process.env.WPT_ROOT,SOURCE,`/${SOURCE}?x`));
  assert.throws(()=>framePlan(process.env.WPT_ROOT,'dom/abort/reason-constructor.html','/dom/abort/reason-constructor.html'));
});
test('stages a separate frame realm before authored scripts', {skip:!process.env.WPT_DOCUMENT_PROBE},()=>{
  const dir=mkdtempSync(join(tmpdir(),'wpt-frame-test-'));
  try {
    const harness=`let result,complete;function setup(){} function add_result_callback(f){result=f} function add_completion_callback(f){complete=f} function done(){complete([],{status:0})}`;
    const source=`const f=document.querySelector('iframe'),w=f.contentWindow;if(w.Node===Node||w.Object===Object||w.document.defaultView!==w||w.frameElement!==f)throw Error('bad realm')`;
    const probe=join(dir,'probe.js'),html=join(dir,'fixture.html');writeFileSync(probe,makeFrameProbe([harness,source]));writeFileSync(html,'<!doctype html><body><iframe></iframe></body>');
    const run=spawnSync(process.env.WPT_DOCUMENT_PROBE,[probe,html],{encoding:'utf8',timeout:12000});
    assert.equal(run.status,0,run.stderr);assert.equal(JSON.parse(run.stdout).complete.status,0);
  } finally {rmSync(dir,{recursive:true,force:true});}
});

test('refuses frame navigation and extra frames', {skip:!process.env.WPT_DOCUMENT_PROBE},()=>{
  const dir=mkdtempSync(join(tmpdir(),'wpt-frame-invalid-'));
  try {
    const probe=join(dir,'probe.js'),html=join(dir,'fixture.html');
    writeFileSync(probe,makeFrameProbe(['function setup(){}']));
    for(const markup of ['<iframe src="about:blank"></iframe>','<iframe></iframe><iframe></iframe>']) {
      writeFileSync(html,`<!doctype html><body>${markup}</body>`);
      const run=spawnSync(process.env.WPT_DOCUMENT_PROBE,[probe,html],{encoding:'utf8',timeout:12000});
      assert.notEqual(run.status,0);
    }
  } finally {rmSync(dir,{recursive:true,force:true});}
});
