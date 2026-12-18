import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync,mkdtempSync,mkdirSync,writeFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';import {join} from 'node:path';
import {createEnvironment} from '../../src/runtime/index.mjs';
import {generatedPlan,executeGenerated} from './nodes-generated-worker.mjs';
import {XML_CLONE_SOURCE,XML_CLONE_MODEL,validXmlCloneResources} from './cohorts/npm-xml-clone.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
const root=process.env.WPT_ROOT,variant='/'+XML_CLONE_SOURCE.replace(/\.js$/,'.html');
const names=[XML_CLONE_SOURCE,'resources/testharness.js','resources/testharnessreport.js'];
const hashes=dir=>Object.fromEntries(names.map(name=>[name,createHash('sha256').update(readFileSync(join(dir,name))).digest('hex')]));
test('exact XML clone resources and runtime DOMParser are required',{skip:!root},async()=>{
 const expected=hashes(root);assert.equal(validXmlCloneResources(expected),true);
 for(const name of names)assert.equal(validXmlCloneResources({...expected,[name]:'wrong'}),false,name);
 const plan=generatedPlan(root,XML_CLONE_SOURCE,variant,expected);
 const missing=html=>{const env=createEnvironment(html);env.globalKeys=env.globalKeys.filter(key=>key!=='DOMParser');return env;};
 await assert.rejects(executeGenerated(plan,missing),/runtime DOMParser unavailable/);
 const actual=await executeGenerated(plan);assert.equal(actual.complete.status,0);assert.equal(actual.results.length,3);assert.equal(actual.windowHost.model,XML_CLONE_MODEL);
 plan.source+='\n';await assert.rejects(executeGenerated(plan),/unverified guarded plan/);
});
test('changed XML clone resources reject even refreshed preflight',{skip:!root},()=>{
 const tmp=mkdtempSync(join(tmpdir(),'wpt-xml-clone-'));
 try {mkdirSync(join(tmp,'dom/nodes'),{recursive:true});mkdirSync(join(tmp,'resources'));
  for(const changed of names){for(const name of names){let bytes=readFileSync(join(root,name));if(name===changed)bytes=Buffer.concat([bytes,Buffer.from('\n// changed')]);writeFileSync(join(tmp,name),bytes);}
   assert.throws(()=>generatedPlan(tmp,XML_CLONE_SOURCE,variant,hashes(tmp)),/unreviewed XML clone resources/,changed);
  }
 } finally {rmSync(tmp,{recursive:true,force:true});}
});
test('old XML clone reports lack required split-window evidence',()=>{
 assert.equal(validWindowHost('npm',{file:XML_CLONE_SOURCE}),false);
 assert.equal(validWindowHost('npm',{file:XML_CLONE_SOURCE,windowHost:{model:'wrong'}}),false);
 assert.equal(validWindowHost('npm',{file:XML_CLONE_SOURCE,windowHost:{model:XML_CLONE_MODEL}}),true);
});

test('XML clone uses the same exact variant on all hosts',async()=>{
 const {readCohorts,plan,provisionalHost}=await import('./battery-plan.mjs');const {dispatch}=await import('./dispatch.mjs');const {fileURLToPath}=await import('node:url');
 const cohorts=await readCohorts(fileURLToPath(new URL('./cohorts',import.meta.url)));
 const [row,query]=plan([{path:XML_CLONE_SOURCE,type:'testharness',variants:[{url:variant},{url:variant+'?x=1'}]}],cohorts);
 assert.deepEqual(row.support,{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'});const route=dispatch(row,'npm',{});
 assert.equal(route.script,'nodes-generated-worker.mjs');assert.equal(provisionalHost('npm',route),'runtime-domparser-split-window');assert.equal(dispatch(query,'npm',{}),null);
});
