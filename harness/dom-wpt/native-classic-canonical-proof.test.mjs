import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,mkdirSync,writeFileSync,existsSync} from 'node:fs';
import {loadavg,availableParallelism} from 'node:os';
import {createHash} from 'node:crypto';
import {canonicalClassicScripts} from './native-classic-canonical-proof.mjs';
import {nativeClassicPlan,runClassicProbe} from './ranges-classic-worker.mjs';
import {nativeAssertionHarness,validNativeAssertionHost} from './native-assertion-delivery.mjs';
import {validNativeAssertionEvidence} from './native-assertion-scope.mjs';
import {validClassicEvidence} from './cohorts/range-classic.mjs';
import {consumeClassicAssertionProof} from './npm-classic-assertion-proof.mjs';
import {prepareBatteryReport} from './battery-run.mjs';
const root=process.env.WPT_ROOT,probe=process.env.WPT_CLASSIC_PROBE,out=process.env.WPT_CANONICAL_EVIDENCE_OUT;
const sha=value=>createHash('sha256').update(value).digest('hex');
// Original subtest identities from the pinned Chrome 158 control, not outcomes.
const names={
  'dom/ranges/Range-mutations-dataChange.html':[2808,'991a362bc1912e735b30fb7f5bb2482723b5d70ee4a8be5c1e2b433277aa469f'],
  'dom/ranges/Range-mutations-replaceData.html':[1146,'bfa0f4d12179565e9b800be4138f1142f566e8079b9bc2daa8b069af2036782d'],
  'dom/ranges/Range-selectNode.html':[292,'4b8d345914720204fefc0c4ecc39bb779596287dde8d80d33e2625e2b47d5c5e'],
};
function save(name,data){if(out){mkdirSync(out,{recursive:true});let path=out+'/'+name+'.json';if(existsSync(path))path=out+'/'+name+'-'+Date.now()+'.json';writeFileSync(path,JSON.stringify(data,null,2)+'\n');}}
test('canonical classic proof rejects an unpinned harness or reserved host source',()=>{
  assert.throws(()=>canonicalClassicScripts(['unreviewed','authored']),/not pinned/);
  assert.throws(()=>canonicalClassicScripts(['unreviewed','__nativeClassicCanonicalReceipt']),/invalid/);
});
test('canonical instrumentation preserves every strict authored script boundary',{skip:!root},()=>{
  const harness=readFileSync(root+'/resources/testharness.js','utf8'),helper='"use strict"; var helper=1;',authored='"use strict"; helper++;';
  const input=[harness,helper,authored],result=canonicalClassicScripts(input);
  assert.equal(result.length,input.length);assert.deepEqual(result.slice(1),[helper,authored]);
  assert.ok(result[0].includes(nativeAssertionHarness(harness)));assert.equal(input[0],harness);
});
for(const mode of ['chrome-158','spec'])for(const [file,[count,hash]]of Object.entries(names))test('real canonical classic '+mode+' '+file,{skip:!root||!probe,timeout:70000},()=>{
  const old=process.env.TURBO_DOM_WPT_CONFORMANCE;
  try{
    process.env.TURBO_DOM_WPT_CONFORMANCE=mode;
    const hostLoadBefore=loadavg(),start=performance.now(),plan=nativeClassicPlan(root,file),result=runClassicProbe(plan,probe),row={...result,variant:'/'+file};
    save(mode+'-'+file.split('/').at(-1),{diagnostic:true,elapsedMs:performance.now()-start,hostLoadBefore,hostLoadAfter:loadavg(),logicalCpuCount:availableParallelism(),...row});
    assert.equal(result.outcome,undefined,file+':'+result.reason);assert.equal(result.complete?.status,0,file);
    assert.equal(result.results.length,count,file);assert.ok(result.results.every(row=>row.status===0),file);
    assert.equal(sha(JSON.stringify(result.results.map(row=>row.name).sort())),hash,file);
    assert.equal(validNativeAssertionHost(result.assertionHost),true,file);
    assert.equal(validNativeAssertionEvidence('browserEnv',row),true,file);
    assert.equal(validClassicEvidence(result.classicHost,file,'browserEnv'),true,file);
    assert.equal(prepareBatteryReport(result,'browserEnv',{source:file,url:'/'+file,type:'testharness'},result.resources,true).outcome,'complete',file);
    const mutations=[proof=>{proof.captureSha256='0'.repeat(64);},proof=>{proof.assertionRoot=false;},proof=>{proof.observations.pop();}];
    for(const [index,mutate]of mutations.entries()){
      const changed=structuredClone(row);mutate(changed.assertionHost);
      assert.equal(validNativeAssertionEvidence('browserEnv',changed),false);
      save(mode+'-'+file.split('/').at(-1)+'-tampered-'+index,changed);
    }
  }finally{if(old===undefined)delete process.env.TURBO_DOM_WPT_CONFORMANCE;else process.env.TURBO_DOM_WPT_CONFORMANCE=old;}
});
test('poisoning assertions after nine sentinels still fails the canonical gate',{skip:!root||!probe,timeout:30000},()=>{
  const file='dom/ranges/Range-selectNode.html',plan=nativeClassicPlan(root,file);
  plan.scripts[plan.scripts.length-1]+='\nadd_completion_callback(()=>{assert_true=function(){};});';
  const result=runClassicProbe(plan,probe);save('poisoned-after-nine',result);
  assert.equal(result.outcome,'harness-error');assert.equal(result.results.length,292);
  assert.equal(consumeClassicAssertionProof(result.hostAssertionResults.slice(),0),true);
  assert.equal(validNativeAssertionHost(result.assertionHost),false);
  assert.equal(validNativeAssertionEvidence('browserEnv',{...result,variant:'/'+file}),false);
});
