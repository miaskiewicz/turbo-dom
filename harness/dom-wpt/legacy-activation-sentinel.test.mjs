import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, existsSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { LEGACY_ACTIVATION_SOURCE as file, LEGACY_SENTINEL_NAME, LEGACY_SENTINEL_MESSAGE, consumeLegacySentinel, validLegacyResources } from './legacy-activation-sentinel.mjs';
import { expectsWindowHost, validWindowHost } from './cohorts/npm-window-events.mjs';
import { provisionalHost } from './battery-plan.mjs';

const root = process.env.WPT_ROOT || '/private/tmp/turbo-dom-wpt-checkout';
const available = existsSync(`${root}/${file}`);
const digest = value => createHash('sha256').update(value).digest('hex');
function plan() {
  const read = path => readFileSync(`${root}/${path}`, 'utf8');
  const source = read(file), harness = read('resources/testharness.js'), reporter = read('resources/testharnessreport.js');
  return { file, source, harness, scripts: [], resources: { [file]: digest(source), 'resources/testharness.js': digest(harness), 'resources/testharnessreport.js': digest(reporter) } };
}
test('legacy sentinel rejects missing or wrong assertion', () => {
  const valid = {name:LEGACY_SENTINEL_NAME,status:1,message:LEGACY_SENTINEL_MESSAGE};
  for (const row of [undefined, {...valid,status:0}, {...valid,message:'setup failed'}, {...valid,name:'other'}]) {
    const results = row ? [row] : [];
    assert.equal(consumeLegacySentinel(results,0), false);
  }
  const results = [{name:'prior'}, valid];
  assert.equal(consumeLegacySentinel(results,1), true);
  assert.deepEqual(results,[{name:'prior'}]);
});
test('old results fail and both engines stay provisional', () => {
  for (const engine of ['npm','browserEnv']) {
    assert.equal(expectsWindowHost(engine,file),true);
    assert.equal(validWindowHost(engine,{file}),false);
    const binding = engine === 'npm' ? 'split-vm-global' : 'native-window';
    const windowHost={model:'legacy-activation-sentinel',assertion:'captured-wpt-failure',binding};
    assert.equal(validWindowHost(engine,{file,windowHost}),true);
    assert.equal(validWindowHost(engine,{file,windowHost:{...windowHost,assertion:'failed'}}),false);
    assert.equal(provisionalHost(engine,{args:[file]}),'legacy-activation-sentinel');
  }
});
test('npm runs real sentinel and rejects missed listener', {skip:!available}, () => {
  const input = plan();
  assert.equal(validLegacyResources(input.resources),true);
  const script = `
    import {executeGenerated} from ${JSON.stringify(new URL('./nodes-generated-worker.mjs',import.meta.url).href)};
    import {createEnvironment} from ${JSON.stringify(new URL('../../src/runtime/index.mjs',import.meta.url).href)};
    const input=${JSON.stringify(input)};
    const result=await executeGenerated(input);
    if(result.complete?.status!==0 || result.results.length!==1 || result.results[0].name!=='Use NONE phase during legacy-pre-activation behavior') throw Error('real fixture failed');
    const broken=html=>{const env=createEnvironment(html), original=env.document.createElement.bind(env.document);env.document.createElement=(name,...args)=>{const element=original(name,...args);if(name==='input'){const add=element.addEventListener.bind(element);element.addEventListener=(type,...rest)=>type==='change'?undefined:add(type,...rest);}return element;};return env;};
    let rejected=false;try{await executeGenerated(input,broken)}catch(e){rejected=/legacy activation sentinel failed/.test(e.message)}if(!rejected)throw Error('missing listener passed');
    const vm=(await import('node:vm')).default;
    const {LEGACY_SENTINEL,consumeLegacySentinel}=await import(${JSON.stringify(new URL('./legacy-activation-sentinel.mjs',import.meta.url).href)});
    for(const mode of ['swallowed','setup']) {
      const env=createEnvironment('<!doctype html><html><head></head><body></body></html>'),sandbox={};
      for(const key of env.globalKeys) if(typeof key==='string')try{sandbox[key]=env.window[key]}catch{}
      const context=vm.createContext(sandbox);context.self=context.window=context.parent=context.top=context.globalThis=context;
      context.setTimeout=()=>1;context.clearTimeout=()=>{};context.setInterval=()=>1;context.clearInterval=()=>{};
      vm.runInContext(input.harness,context);context.setup({explicit_done:true});const rows=[];context.add_result_callback(t=>rows.push({name:t.name,status:t.status,message:t.message}));
      if(mode==='swallowed')context.assert_unreached=()=>{};
      else {const orig=env.document.createElement.bind(env.document);env.document.createElement=(name,...args)=>{if(name==='input')throw Error('bad setup');return orig(name,...args)}}
      vm.runInContext(LEGACY_SENTINEL,context);if(consumeLegacySentinel(rows,0))throw Error(mode+' passed');env.reset?.();
    }
    process.exit(0);
  `;
  const result=spawnSync(process.execPath,['--input-type=module','--eval',script],{encoding:'utf8',timeout:15000});
  assert.equal(result.status,0,result.stderr);
  assert.equal(validLegacyResources({...input.resources,'resources/testharness.js':'0'.repeat(64)}),false);
});

test('native sentinel rejects a missed listener and swallowed assertion', {skip:!available || !existsSync('/private/tmp/turbo-dom-port-check-2cee/debug/examples/parity_probe')}, async () => {
  const {makeGeneratedProbe}=await import('./browser-env-generated.mjs');
  const {mkdtempSync,writeFileSync,rmSync}=await import('node:fs');
  const {tmpdir}=await import('node:os');
  const {join}=await import('node:path');
  const input=plan(), dir=mkdtempSync(join(tmpdir(),'legacy-wpt-'));
  const probe='/private/tmp/turbo-dom-port-check-2cee/debug/examples/parity_probe';
  try {
    for (const [name,patch,ok] of [
      ['good','',true],
      ['missed',`const orig=EventTarget.prototype.addEventListener;EventTarget.prototype.addEventListener=function(type,...args){if(this.nodeName==='INPUT' && type==='change')return;return orig.call(this,type,...args)};`,false],
      ['swallowed',`globalThis.assert_unreached=()=>{};`,false],
      ['setup',`const orig=document.createElement.bind(document);document.createElement=function(name,...args){if(name==='input')throw new Error('bad setup');return orig(name,...args)};`,false],
    ]) {
      const path=join(dir,`${name}.js`);
      writeFileSync(path,makeGeneratedProbe([`${input.harness}\n;${patch}`,input.source],{legacyActivationSentinel:true}));
      const result=spawnSync(probe,[path],{encoding:'utf8',timeout:12000});
      let data;try{data=JSON.parse(result.stdout)}catch{}
      if(ok){assert.equal(result.status,0,result.stderr);assert.equal(data?.windowHost?.assertion,'captured-wpt-failure');assert.equal(data?.results?.length,1);}
      else assert.notEqual(data?.windowHost?.assertion,'captured-wpt-failure',name);
    }
  } finally {rmSync(dir,{recursive:true,force:true});}
});
