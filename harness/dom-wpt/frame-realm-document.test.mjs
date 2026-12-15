import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { framePlan, makeFrameProbe, executeFrame, SOURCE, BLOBS, frameRequirements, validFrameEvidence, validFrameModeEvidence } from './frame-realm-document.mjs';

test('admits only the pinned blank-frame document', {skip:!process.env.WPT_ROOT},()=>{
  for (const file of Object.keys(BLOBS)) assert.equal(framePlan(process.env.WPT_ROOT,file,`/${file}`).file,file);
  assert.throws(()=>framePlan(process.env.WPT_ROOT,SOURCE,`/${SOURCE}?x`));
  assert.throws(()=>framePlan(process.env.WPT_ROOT,'dom/abort/event.any.js','/dom/abort/event.any.html'));
});
test('stages a separate frame realm before authored scripts', {skip:!process.env.WPT_DOCUMENT_PROBE},()=>{
  const dir=mkdtempSync(join(tmpdir(),'wpt-frame-test-'));
  try {
    const harness=`let result,complete;function setup(){} function add_result_callback(f){result=f} function add_completion_callback(f){complete=f} function done(){complete([],{status:0})}`;
    const source=`const f=document.querySelector('iframe'),w=f.contentWindow;if(w.Node===Node||w.Object===Object||w.document.defaultView!==w||w.frameElement!==f)throw Error('bad realm')`;
    const probe=join(dir,'probe.js'),html=join(dir,'fixture.html');writeFileSync(probe,makeFrameProbe([harness,source]));writeFileSync(html,'<!doctype html><body><iframe></iframe></body>');
    const run=spawnSync(process.env.WPT_DOCUMENT_PROBE,[probe,html],{encoding:'utf8',timeout:12000});
    assert.equal(run.status,0,run.stderr);const data=JSON.parse(run.stdout);assert.equal(data.complete.status,0);assert.equal(data.frameHost.model,'native-same-origin-blank-frame');assert.equal(typeof data.frameHost.frames[0].replaced,'boolean');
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

test('stages two independently branded frames with their ids', {skip:!process.env.WPT_DOCUMENT_PROBE},()=>{
  const dir=mkdtempSync(join(tmpdir(),'wpt-frame-pair-'));
  try {
    const harness=`function setup(){} function add_result_callback(){} function add_completion_callback(f){globalThis.complete=f} function done(){complete([],{status:0})}`;
    const source=`const a=document.getElementById('a').contentWindow,b=document.getElementById('b').contentWindow;if(a===b||a.Object===b.Object||a.Node===b.Node)throw Error('same realm')`;
    const probe=join(dir,'probe.js'),html=join(dir,'fixture.html');writeFileSync(probe,makeFrameProbe([harness,source],['a','b']));writeFileSync(html,'<!doctype html><body><iframe id=a></iframe><iframe id=b></iframe></body>');
    const run=spawnSync(process.env.WPT_DOCUMENT_PROBE,[probe,html],{encoding:'utf8',timeout:12000});
    assert.equal(run.status,0,run.stderr);assert.equal(JSON.parse(run.stdout).complete.status,0);
  } finally {rmSync(dir,{recursive:true,force:true});}
});

test('classifies a native probe timeout as timeout',()=>{
  const result=executeFrame({file:SOURCE,variant:`/${SOURCE}`,html:'',scripts:[''],resources:{}},'unused',()=>({error:Object.assign(new Error('timeout'),{code:'ETIMEDOUT'})}));
  assert.equal(result.outcome,'timeout');assert.deepEqual(result.results,[]);
});

test('reports the static frame named-global shim', {skip:!process.env.WPT_DOCUMENT_PROBE},()=>{
  const dir=mkdtempSync(join(tmpdir(),'wpt-frame-name-'));
  try {
    const harness=`function setup(){} function add_result_callback(){} function add_completion_callback(f){globalThis.complete=f} function done(){complete([],{status:0})}`;
    const source=`if(window.iframe!==document.getElementById('iframe')||iframe.contentWindow===window)throw Error('bad named frame')`;
    const probe=join(dir,'probe.js'),html=join(dir,'fixture.html');writeFileSync(probe,makeFrameProbe([harness,source],['iframe'],['iframe']));writeFileSync(html,'<!doctype html><body><iframe id=iframe></iframe></body>');
    const run=spawnSync(process.env.WPT_DOCUMENT_PROBE,[probe,html],{encoding:'utf8',timeout:12000});
    assert.equal(run.status,0,run.stderr);assert.deepEqual(JSON.parse(run.stdout).frameHost.namedGlobals,['iframe']);
  } finally {rmSync(dir,{recursive:true,force:true});}
});

test('named document host needs exact evidence', () => {
  const file='dom/nodes/moveBefore/moveBefore-dir.html', plan=frameRequirements(file);
  assert.deepEqual(plan,{ids:[],named:['target','inner','dest']});
  assert.equal(validFrameEvidence({model:'native-document-named-globals',frames:[],namedGlobals:plan.named},plan),true);
  assert.equal(validFrameEvidence({model:'native-document-named-globals',frames:[],namedGlobals:['target']},plan),false);
});

test('moveBefore style fixtures require real moves and exact named bindings', {skip:!process.env.WPT_ROOT || !process.env.WPT_DOCUMENT_PROBE},()=>{
  for(const [name,named,count] of [
    ['moveBefore-child-list-selector-invalidation',['container'],9],
    ['moveBefore-selector-matching',['new_parent','mv','target'],1],
  ]) {
    const file=`dom/nodes/moveBefore/${name}.html`, plan=framePlan(process.env.WPT_ROOT,file,`/${file}`);
    assert.deepEqual(plan.named,named);
    const good=executeFrame(plan,process.env.WPT_DOCUMENT_PROBE);
    assert.equal(good.complete.status,0); assert.equal(good.results.length,count);
    assert.ok(good.results.every(result=>result.status===0));
    assert.equal(validFrameEvidence(good.frameHost,plan),true);
    if(name==='moveBefore-selector-matching') {assert.equal(good.frameHost.layoutFlush,'not-probed'); assert.equal(validFrameEvidence({...good.frameHost,layoutFlush:undefined},plan),false);}
    assert.equal(validFrameEvidence({...good.frameHost,namedGlobals:[]},plan),false);
    const broken={...plan,scripts:[plan.scripts[0],`Element.prototype.moveBefore=function(){};\n${plan.scripts[1]}`]};
    const negative=executeFrame(broken,process.env.WPT_DOCUMENT_PROBE);
    assert.equal(negative.complete.status,0); assert.equal(negative.results.length,count);
    assert.ok(negative.results.every(result=>result.status===1));
  }
});


test('repeated computed style reads observe moveBefore invalidation', {skip:!process.env.WPT_DOCUMENT_PROBE},()=>{
  const dir=mkdtempSync(join(tmpdir(),'wpt-move-style-cache-'));
  try {
    const harness=`function setup(){} function add_result_callback(){} function add_completion_callback(f){globalThis.complete=f} function done(){complete([],{status:0})}`;
    const source=`const a=document.getElementById('a'),b=document.getElementById('b'),m=document.getElementById('m');for(let i=0;i<3;i++)if(getComputedStyle(a).color!=='rgb(0, 128, 0)'||getComputedStyle(b).color==='rgb(0, 128, 0)')throw Error('initial style');b.moveBefore(m,null);for(let i=0;i<3;i++)if(getComputedStyle(a).color==='rgb(0, 128, 0)'||getComputedStyle(b).color!=='rgb(0, 128, 0)')throw Error('stale style')`;
    const probe=join(dir,'probe.js'),html=join(dir,'fixture.html');
    writeFileSync(probe,makeFrameProbe([harness,source],[],[]));
    writeFileSync(html,'<!doctype html><style>.x:has(> .marked){color:green}</style><div class=x id=a><span class=marked id=m></span></div><div class=x id=b></div>');
    const run=spawnSync(process.env.WPT_DOCUMENT_PROBE,[probe,html],{encoding:'utf8',timeout:12000});
    assert.equal(run.status,0,run.stderr);assert.equal(JSON.parse(run.stdout).complete.status,0);
  } finally {rmSync(dir,{recursive:true,force:true});}
});

test('explicit frame mode proof rejects missing or mixed child policy',()=>{
  const plan={ids:['a','b'],named:[]};
  const host={model:'native-same-origin-blank-frame',frames:[{id:'a',replaced:true,conformanceAccepted:true},{id:'b',replaced:false,conformanceAccepted:true}],namedGlobals:[],conformance:{mode:'spec',control:'pi-replacement-character',rootAccepted:true}};
  assert.equal(validFrameModeEvidence(host,plan,'spec'),true);
  for(const mutate of [x=>delete x.conformance,x=>x.conformance.mode='chrome-158',x=>x.conformance.rootAccepted=false,x=>delete x.frames[1].conformanceAccepted,x=>x.frames[1].conformanceAccepted=false]) {const bad=structuredClone(host);mutate(bad);assert.equal(validFrameModeEvidence(bad,plan,'spec'),false);}
  assert.equal(validFrameModeEvidence(host,plan,'chrome-158'),false);
});

test('native frame mode receipt rejects a child mismatch before fixture code',{skip:!process.env.WPT_DOCUMENT_PROBE},()=>{
  const dir=mkdtempSync(join(tmpdir(),'wpt-frame-mode-negative-'));
  try {
    const harness=`function setup(){} function add_result_callback(){} function add_completion_callback(f){globalThis.complete=f} function done(){complete([],{status:0})}`;
    const probe=join(dir,'probe.js'),html=join(dir,'fixture.html');
    writeFileSync(html,'<!doctype html><body><iframe></iframe></body>');
    const source=makeFrameProbe([harness,''],[null],[],null,'chrome-158');
    const marker='const conformanceAccepted=check(child.document)';
    assert.equal(source.split(marker).length,2);
    for(const mismatch of [false,true]) {
      writeFileSync(probe,mismatch?source.replace(marker,'const conformanceAccepted=true'):source);
      const run=spawnSync(process.env.WPT_DOCUMENT_PROBE,[probe,html],{encoding:'utf8',timeout:12000,env:{...process.env,TURBO_DOM_WPT_CONFORMANCE:'chrome-158'}});
      if(mismatch) {assert.notEqual(run.status,0);assert.match(run.stderr,/child frame DOM conformance mismatch/);}
      else {assert.equal(run.status,0,run.stderr);assert.equal(validFrameModeEvidence(JSON.parse(run.stdout).frameHost,{ids:[null],named:[]},'chrome-158'),true);}
    }
  } finally {rmSync(dir,{recursive:true,force:true});}
});
