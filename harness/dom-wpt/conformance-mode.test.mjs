import {test} from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,writeFileSync,rmSync,readdirSync,readFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
import {runWorker} from './worker-process.mjs';
import {CONFORMANCE_ENV,conformanceMode,validModeEvidence} from './conformance-mode.mjs';

const wrapper = new URL('./npm-conformance-runtime.mjs',import.meta.url).href;
const runtime = new URL('../../src/runtime/index.mjs',import.meta.url).href;
test('mode transport defaults to Chrome and rejects unknown policy',()=>{
  assert.equal(conformanceMode(),'chrome-158');
  assert.equal(conformanceMode('chrome'),'chrome-158');
  for (const mode of ['chrome-158','spec']) assert.equal(conformanceMode(mode),mode);
  for (const mode of [null,'','chrome-159','SPEC',1,{}]) assert.throws(()=>conformanceMode(mode),/conformance/);
});
test('parallel workers select actual policy with no environment or runtime default leak',async()=>{
  const dir=mkdtempSync(join(tmpdir(),'wpt-mode-'));
  const original=process.env[CONFORMANCE_ENV];
  try {
    const script=join(dir,'mode.mjs');
    writeFileSync(script,`import assert from 'node:assert/strict';
      import {createEnvironment} from ${JSON.stringify(wrapper)};
      import {createEnvironment as raw} from ${JSON.stringify(runtime)};
      const mode=process.env.${CONFORMANCE_ENV};
      const html='<body><i name=x></i><b id=x></b>';
      const first=createEnvironment(html);
      assert.equal(first.document.body.children.namedItem('x').tagName,mode==='spec'?'I':'B');
      process.env.${CONFORMANCE_ENV}=mode==='spec'?'chrome-158':'spec';
      const other=createEnvironment(html);
      assert.equal(other.document.body.children.namedItem('x').tagName,mode==='spec'?'B':'I');
      assert.equal(first.document.body.children.namedItem('x').tagName,mode==='spec'?'I':'B');
      assert.equal(raw(html).document.body.children.namedItem('x').tagName,'B');
      assert.throws(()=>createEnvironment(html,{domConformance:mode}),/mismatch/);
      console.log(JSON.stringify({mode}));`);
    const runs=await Promise.all(['spec','chrome-158'].map(mode=>runWorker(script,[],{timeout:10000,env:{[CONFORMANCE_ENV]:mode}})));
    for(const [i,mode] of ['spec','chrome-158'].entries()) {
      assert.equal(runs[i].status,0,runs[i].stderr);
      assert.equal(JSON.parse(runs[i].stdout).mode,mode);
      const controls=runs[i].execution.trace.filter(row=>row.stage==='dom-conformance');
      assert.deepEqual(controls.map(row=>row.mode),[mode,mode==='spec'?'chrome-158':'spec']);
      assert.equal(validModeEvidence(runs[i].execution,'npm',mode),false,'mixed mode worker cannot attest a battery row');
    }
    assert.equal(process.env[CONFORMANCE_ENV],original);
  } finally {rmSync(dir,{recursive:true,force:true});}
});
test('mode attestation rejects missing, wrong, or forged-control evidence',()=>{
  const row={stage:'dom-conformance',engine:'npm',mode:'spec',control:'pi-replacement-character',accepted:true};
  assert.equal(validModeEvidence({traceTruncated:false,trace:[row]},'npm','spec'),true);
  for (const trace of [[],[{...row,mode:'chrome-158'}],[{...row,accepted:false}],[{...row,control:'label-only'}],[row,{...row,accepted:false}]]) assert.equal(validModeEvidence({traceTruncated:false,trace},'npm','spec'),false);
});
const probe=process.env.WPT_MODE_PARITY_PROBE;
test('native probe selects and proves actual binding policy',{skip:!probe},()=>{
  const dir=mkdtempSync(join(tmpdir(),'wpt-native-mode-'));
  try {
    const path=join(dir,'probe.js'),fixture=join(dir,'fixture.html');
    writeFileSync(fixture,'<!doctype html><body>');
    writeFileSync(path,`(async()=>JSON.stringify({collection:(()=>{const d=document.implementation.createHTMLDocument();d.body.innerHTML='<i name=x></i><b id=x></b>';return d.body.children.namedItem('x').tagName})()}))()`);
    for(const mode of ['spec','chrome-158']) {
      const run=spawnSync(probe,[path,fixture],{encoding:'utf8',env:{...process.env,[CONFORMANCE_ENV]:mode},timeout:10000});
      assert.equal(run.status,0,run.stderr);
      assert.equal(JSON.parse(run.stdout).collection,mode==='spec'?'I':'B');
      const evidence=run.stderr.split('\n').find(row=>row.startsWith('turbo-dom-wpt-conformance:'));
      assert.ok(evidence);
      const control=JSON.parse(evidence.slice('turbo-dom-wpt-conformance:'.length));
      assert.equal(validModeEvidence({traceTruncated:false,trace:[{stage:'dom-conformance',...control}]},'browserEnv',mode),true);
    }
    for(const version of ['158','latest']) {
      const run=spawnSync(probe,[path,fixture],{encoding:'utf8',env:{...process.env,[CONFORMANCE_ENV]:'chrome',TURBO_DOM_WPT_CHROME_VERSION:version},timeout:10000});
      assert.equal(run.status,0,run.stderr);assert.equal(JSON.parse(run.stdout).collection,'B');
      assert.match(run.stderr,/"mode":"chrome-158"/);
    }
    const unsupported=spawnSync(probe,[path,fixture],{encoding:'utf8',env:{...process.env,[CONFORMANCE_ENV]:'chrome',TURBO_DOM_WPT_CHROME_VERSION:'159'},timeout:10000});
    assert.notEqual(unsupported.status,0);assert.equal(unsupported.stdout,'');assert.match(unsupported.stderr,/unsupported.*159/);
    const invalid=spawnSync(probe,[path,fixture],{encoding:'utf8',env:{...process.env,[CONFORMANCE_ENV]:'invalid'},timeout:10000});
    assert.notEqual(invalid.status,0);assert.equal(invalid.stdout,'');
  } finally {rmSync(dir,{recursive:true,force:true});}
});

test('battery rejects invalid or inapplicable explicit mode before WPT access',()=>{
  const runner=new URL('./battery-run.mjs',import.meta.url).pathname;
  for(const [engine,mode,message] of [['npm','invalid','dom conformance:'],['chrome','spec','applies to npm and browserEnv only']]) {
    const run=spawnSync(process.execPath,[runner,'--execute','--wpt','/missing-wpt-root','--engine',engine,'--dom-conformance',mode],{encoding:'utf8',timeout:10000});
    assert.notEqual(run.status,0);assert.ok(run.stderr.includes(message),run.stderr);assert.equal(run.stdout,'');
  }
});

test('mode attestation rejects missing/truncated traces and all conflicting controls',()=>{
  const row={stage:'dom-conformance',engine:'npm',mode:'spec',control:'pi-replacement-character',accepted:true};
  for(const execution of [{trace:[row]},{traceTruncated:true,trace:[row]},{traceTruncated:false,trace:[row,{...row,engine:'browserEnv'}]},{traceTruncated:false,trace:[row,{stage:'invalid-trace'}]},{traceTruncated:false,trace:[row,{stage:'truncated-trace'}]},{traceTruncated:false,trace:[row,'malformed']}]) assert.equal(validModeEvidence(execution,'npm','spec'),false);
});

test('nested harness hosts cannot bypass the trusted npm document factories',()=>{
  const root=fileURLToPath(new URL('.',import.meta.url));
  const bypasses=readdirSync(root,{recursive:true}).filter(file=>file.endsWith('.mjs') && !file.endsWith('.test.mjs') && file!=='npm-conformance-runtime.mjs').filter(file=>/from\s*['"][^'"]*src\/runtime\/(?:index|dom)\.mjs/.test(readFileSync(join(root,file),'utf8')));
  assert.deepEqual(bypasses,[]);
});
const wptRoot=process.env.WPT_ROOT;
test('npm guard environments attest the selected mode in both policies',{skip:!wptRoot},async()=>{
  const dir=mkdtempSync(join(tmpdir(),'wpt-sentinel-mode-'));
  try {
    const script=join(dir,'sentinels.mjs');
    writeFileSync(script,`import {readFileSync} from 'node:fs';
      import {npmSrcSentinel} from ${JSON.stringify(new URL('./cohorts/src-element-sentinel.mjs',import.meta.url).href)};
      import {npmInitSentinel,INIT_GUARD_SOURCES} from ${JSON.stringify(new URL('./cohorts/init-event-sentinel.mjs',import.meta.url).href)};
      const harness=readFileSync(${JSON.stringify(join(wptRoot ?? '', 'resources/testharness.js'))},'utf8');
      console.log(JSON.stringify([npmSrcSentinel(harness),...INIT_GUARD_SOURCES.map(file=>npmInitSentinel(file,harness))]));`);
    for(const mode of ['spec','chrome-158']) {
      const run=await runWorker(script,[],{timeout:10000,env:{[CONFORMANCE_ENV]:mode}});
      assert.equal(run.status,0,run.stderr);assert.deepEqual(JSON.parse(run.stdout),[true,true,true]);
      assert.equal(validModeEvidence(run.execution,'npm',mode),true);
      assert.equal(run.execution.trace.filter(row=>row.stage==='dom-conformance').length,3);
    }
  } finally {rmSync(dir,{recursive:true,force:true});}
});

test('native receipt parser rejects malformed, mixed, and stage-forged subprocess output',async()=>{
  const dir=mkdtempSync(join(tmpdir(),'wpt-native-receipt-parser-'));
  try {
    const script=join(dir,'receipt-worker.mjs');
    writeFileSync(script,`import {spawnSync} from 'node:child_process';
      const stderr=JSON.parse(process.argv[2]).map(raw=>'turbo-dom-wpt-conformance:'+raw+'\\n').join('');
      const run=spawnSync(process.execPath,['-e','process.stderr.write(process.argv[1])',stderr],{encoding:'utf8'});
      if(run.status!==0)throw Error(run.stderr);console.log('{}');`);
    const receipt=mode=>({engine:'browserEnv',mode,control:'pi-replacement-character',accepted:mode==='spec'});
    const run=async rows=>{const result=await runWorker(script,[JSON.stringify(rows)],{timeout:10000});assert.equal(result.status,0,result.stderr);return result.execution};
    for(const mode of ['spec','chrome-158']) {
      const execution=await run([JSON.stringify(receipt(mode))]);
      assert.equal(validModeEvidence(execution,'browserEnv',mode),true);
      assert.equal(validModeEvidence(execution,'browserEnv',mode==='spec'?'chrome-158':'spec'),false);
    }
    const valid=JSON.stringify(receipt('spec'));
    for(const bad of ['{broken','null','[]','"text"',JSON.stringify({...receipt('spec'),stage:'exit'}),JSON.stringify({...receipt('spec'),elapsedMs:0}),JSON.stringify({...receipt('spec'),engine:'npm'}),JSON.stringify({...receipt('spec'),accepted:false}),JSON.stringify({mode:'spec'})]) {
      const execution=await run([valid,bad]);
      assert.equal(validModeEvidence(execution,'browserEnv','spec'),false,bad);
      assert.ok(execution.trace.some(row=>row.stage==='invalid-trace'),bad);
      assert.equal(execution.trace.filter(row=>row.stage==='exit').length,1,'receipt cannot forge a tracer stage');
    }
    const mixed=await run([valid,JSON.stringify(receipt('chrome-158'))]);
    assert.equal(validModeEvidence(mixed,'browserEnv','spec'),false);
    assert.equal(validModeEvidence(mixed,'browserEnv','chrome-158'),false);
  } finally {rmSync(dir,{recursive:true,force:true});}
});

test('latest and explicit supported Chrome versions keep canonical attestation IDs',async()=>{
 const {conformanceProfile,CHROME_VERSION_ENV,canonicalConformanceMode,expectedPiAcceptance}=await import('./conformance-mode.mjs');
 for(const version of [undefined,'latest','158',158]){
  assert.equal(conformanceMode('chrome',version),'chrome-158');
  assert.equal(conformanceProfile('chrome',version).recordedChromeVersion,'158.0.8127.88');
 }
 assert.equal(canonicalConformanceMode('chrome'),false);assert.equal(canonicalConformanceMode('chrome-159'),false);
 assert.equal(canonicalConformanceMode('chrome-158'),true);assert.equal(expectedPiAcceptance('chrome-158'),false);assert.equal(expectedPiAcceptance('spec'),true);
 for(const version of ['159','0158','158.0','0','-1','',null,{},158.5])assert.throws(()=>conformanceMode('chrome',version),/conformance/);
 assert.throws(()=>conformanceMode('spec','158'),/cannot be used with spec/);
 assert.throws(()=>conformanceMode('chrome-158','latest'),/requires/);
 assert.equal(CHROME_VERSION_ENV,'TURBO_DOM_WPT_CHROME_VERSION');
 const runner=new URL('./battery-run.mjs',import.meta.url).pathname;
 for(const args of [ ['--chrome-version','159'],['--dom-conformance','spec','--chrome-version','158'],['--chrome-version'],['--chrome-version','158','--chrome-version','158'] ]){
  const run=spawnSync(process.execPath,[runner,'--execute','--engine','npm','--wpt','/missing-wpt-root',...args],{encoding:'utf8',timeout:10000});
  assert.notEqual(run.status,0);assert.equal(run.stdout,'');assert.ok(/Chrome|chromeVersion|Chrome version/.test(run.stderr),run.stderr);
  assert.ok(!run.stderr.includes('ENOENT'),run.stderr);
 }
});

test('version environment selection attests actual npm behavior and rejects159',async()=>{
 const {CHROME_VERSION_ENV}=await import('./conformance-mode.mjs');
 const dir=mkdtempSync(join(tmpdir(),'wpt-profile-version-'));
 try {
  const script=join(dir,'profile.mjs');
  writeFileSync(script,`import assert from 'node:assert/strict';import {createEnvironment} from ${JSON.stringify(wrapper)};const env=createEnvironment('<body>',{domConformance:'chrome',chromeVersion:158});assert.equal(env.conformance.chromeVersion,158);assert.throws(()=>env.document.createProcessingInstruction('\\ufffd',''),{name:'InvalidCharacterError'});console.log(JSON.stringify(env.conformance));`);
  for(const version of ['158','latest']){
   const result=await runWorker(script,[],{timeout:10000,env:{[CONFORMANCE_ENV]:'chrome',[CHROME_VERSION_ENV]:version}});
   assert.equal(result.status,0,result.stderr);assert.equal(JSON.parse(result.stdout).id,'chrome-158');assert.equal(validModeEvidence(result.execution,'npm','chrome-158'),true);
  }
  const bad=await runWorker(script,[],{timeout:10000,env:{[CONFORMANCE_ENV]:'chrome',[CHROME_VERSION_ENV]:'159'}});
  assert.notEqual(bad.status,0);assert.match(bad.stderr,/unsupported.*159/);assert.equal(validModeEvidence(bad.execution,'npm','chrome-158'),false);
 } finally {rmSync(dir,{recursive:true,force:true});}
});
