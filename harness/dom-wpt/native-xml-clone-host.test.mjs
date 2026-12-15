import {test} from 'node:test';
import assert from 'node:assert/strict';
import {nativeXmlCloneProof,validNativeXmlCloneEvidence,NATIVE_XML_CLONE_MODEL as model,NATIVE_XML_CLONE_URL as url,XML_CLONE_SOURCE} from './cohorts/npm-xml-clone.mjs';
import {generatedProbeArgs} from './browser-env-generated.mjs';
import {expectsWindowHost,validWindowHost} from './cohorts/npm-window-events.mjs';

const resources={
 [XML_CLONE_SOURCE]:'02ab40209091d8897d002ddae646868840c52c267f618a0717b941043c8d58d5',
 'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa',
 'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae',
};
const base='https://base.example/a/';
function parser(fault=false){return class {parseFromString(){return {URL:url,baseURI:base,cloneNode(deep){return {baseURI:deep?base:(fault?'about:blank':url)}}}}}}
const doc={URL:url,baseURI:url},location={href:url,origin:'http://wpt.test'};
test('seed and clone proof fails closed',()=>{
 assert.deepEqual(nativeXmlCloneProof(doc,location,parser(),url,model),{model,url,cloneProof:'passed',basePolicy:'chrome-158'});
 assert.throws(()=>nativeXmlCloneProof({...doc,URL:'about:blank'},location,parser(),url,model));
 assert.throws(()=>nativeXmlCloneProof(doc,{...location,href:'http://wrong.test/'},parser(),url,model));
 assert.throws(()=>nativeXmlCloneProof(doc,location,parser(true),url,model));
 assert.throws(()=>nativeXmlCloneProof(doc,location,class{parseFromString(){throw Error('failure')}},url,model));
});
test('exact source and proof required for provisional host',()=>{
 const row={file:XML_CLONE_SOURCE,variant:'/'+XML_CLONE_SOURCE.replace(/\.js$/,'.html'),resources,domConformance:'chrome-158',windowHost:{model,url,cloneProof:'passed',basePolicy:'chrome-158'}};
 assert.equal(expectsWindowHost('browserEnv',row.file),true);
 assert.equal(validWindowHost('browserEnv',row),true);
 for(const bad of [{...row,windowHost:null},{...row,variant:'/wrong'}, {...row,resources:{...resources,[XML_CLONE_SOURCE]:'bad'}},{...row,resources:{...resources,'extra':'bad'}},{...row,windowHost:{model,url,cloneProof:'failed'}}]) assert.equal(validNativeXmlCloneEvidence(bad),false);
});

test('only the exact fixture requests HTTP seed',()=>{
 assert.deepEqual(generatedProbeArgs(XML_CLONE_SOURCE,'probe.js'),['probe.js','--wpt-xml-clone-http']);
 assert.deepEqual(generatedProbeArgs('dom/other.window.js','probe.js'),['probe.js']);
});

test('real generated worker rejects an unseeded probe', {skip: !(process.env.TURBO_DOM_WPT_DIR && process.env.TURBO_DOM_PARITY_PROBE && process.env.TURBO_DOM_UNSEEDED_PROBE)}, async()=>{
 const {spawnSync}=await import('node:child_process');
 const {fileURLToPath}=await import('node:url');
 const runner=fileURLToPath(new URL('./battery-run.mjs',import.meta.url));
 const run=probe=>spawnSync(process.execPath,[runner,'--execute','--wpt',process.env.TURBO_DOM_WPT_DIR,'--engine','browserEnv','--scope','dom','--only','/'+XML_CLONE_SOURCE.replace(/\.js$/,'.html'),'--probe',probe],{encoding:'utf8',timeout:30000,maxBuffer:8*1024*1024});
 const seeded=run(process.env.TURBO_DOM_PARITY_PROBE);
 assert.equal(seeded.status,0,seeded.stderr);
 const row=JSON.parse(seeded.stdout).reports[0];
 assert.equal(row.outcome,'complete');
 assert.equal(validWindowHost('browserEnv',row),true);
 assert.deepEqual(row.results.map(x=>x.status),[0,1,0]);
 const unseeded=run(process.env.TURBO_DOM_UNSEEDED_PROBE);
 assert.equal(unseeded.status,2,unseeded.stderr);
 const bad=JSON.parse(unseeded.stdout).reports[0];
 assert.equal(bad.outcome,'harness-error');
 assert.equal(validWindowHost('browserEnv',bad),false);
});

test('native XML clone proof binds the selected shallow-base policy',()=>{
 const specParser=class{parseFromString(){return {URL:url,baseURI:base,cloneNode(){return {baseURI:base}}}}};
 const proof=nativeXmlCloneProof(doc,location,specParser,url,model,'spec');
 assert.equal(proof.basePolicy,'spec');
 assert.throws(()=>nativeXmlCloneProof(doc,location,specParser,url,model,'chrome-158'),/proof mismatch/);
 assert.throws(()=>nativeXmlCloneProof(doc,location,parser(),url,model,'spec'),/proof mismatch/);
 assert.throws(()=>nativeXmlCloneProof(doc,location,parser(),url,model,'other'),/policy mismatch/);
 const row={file:XML_CLONE_SOURCE,variant:'/'+XML_CLONE_SOURCE.replace(/\.js$/,'.html'),resources,windowHost:proof,domConformance:'spec'};
 assert.equal(validNativeXmlCloneEvidence(row),true);
 assert.equal(validNativeXmlCloneEvidence({...row,domConformance:'chrome-158'}),false);
 assert.equal(validNativeXmlCloneEvidence({...row,windowHost:{...proof,basePolicy:'other'}}),false);
 const missing={...proof};delete missing.basePolicy;assert.equal(validNativeXmlCloneEvidence({...row,windowHost:missing}),false);
 const legacy={...row,windowHost:{model:'native-seeded-http-xml-clone-v1',url,cloneProof:'passed'}};
 assert.equal(validNativeXmlCloneEvidence(legacy),false);
 assert.equal(validNativeXmlCloneEvidence(legacy,{historical:true}),true);
 const noMode={...row};delete noMode.domConformance;assert.equal(validNativeXmlCloneEvidence(noMode),false);
 assert.equal(validWindowHost('browserEnv',legacy),false);
});
