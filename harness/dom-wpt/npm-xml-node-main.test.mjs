import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
import {XML_NODE_MAIN_MODEL,XML_NODE_MAIN_RESOURCES,executeXmlNodeMain,validXmlNodeMainEvidence} from './npm-xml-node-main.mjs';
import {XML_CONTAINS_SOURCE} from './cohorts/npm-xml.mjs';
import {createXmlEnvironment} from './npm-xml-host.mjs';
import {waitCompletion} from './npm-xml-worker.mjs';
import {decodeXml,scriptsForXml} from './xml-browser-env-worker.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
const schema=JSON.parse(readFileSync(new URL('./fixtures/xml-node-main-schema-v1.json',import.meta.url)));
test('XML Node-main evidence binds the exact file, callbacks, parser and private assertion proof',()=>{
 const good=structuredClone(schema.row);assert.equal(good.windowHost.model,XML_NODE_MAIN_MODEL);assert.equal(validXmlNodeMainEvidence(good),true);assert.equal(validWindowHost('npm',good),true);
 for(const mutate of [row=>row.variant+='?x',row=>row.file='other.xml',row=>row.results.pop(),row=>row.results[0].name='changed',row=>row.resources[XML_CONTAINS_SOURCE]='0'.repeat(64),row=>row.resources.extra='0'.repeat(64),row=>row.windowHost.nodeMain.final.registrationRoot=false,row=>row.windowHost.nodeMain.initial.observations[0].identityMatches=false,row=>row.windowHost.nodeMain.callbackFailure='missing',row=>row.windowHost.nodeMain.foreignErrorAssertion='passed',row=>row.windowHost.parserDependencies.ed5='0'.repeat(64)]){
  const bad=structuredClone(good);mutate(bad);assert.equal(validXmlNodeMainEvidence(bad),false);
 }
 const old=structuredClone(good);old.windowHost.model='split-vm-global-real-window';delete old.windowHost.nodeMain;assert.equal(validWindowHost('npm',old),false);
 const failure=structuredClone(good);failure.results[0].status=1;failure.results[0].message='real WPT failure';assert.equal(validXmlNodeMainEvidence(failure),true);
});
test('actual original XML callbacks use genuine Node intrinsics and reject late faults',{skip:!process.env.WPT_ROOT},async()=>{
 const source=decodeXml(readFileSync(join(process.env.WPT_ROOT,XML_CONTAINS_SOURCE))),harness=readFileSync(join(process.env.WPT_ROOT,'resources/testharness.js'),'utf8'),blocks=scriptsForXml(source);
 for(const [name,hash]of Object.entries(XML_NODE_MAIN_RESOURCES))assert.equal(createHash('sha256').update(readFileSync(join(process.env.WPT_ROOT,name))).digest('hex'),hash);
 const {SaxesParser}=await import('saxes'),originals={TypeError,Array,Object,Function};
 for(const fault of ['', 'assert_false=()=>{};', 'test=()=>{};', 'TypeError=Error;']){
  const env=createXmlEnvironment(source,'application/xml','http://localhost/'+XML_CONTAINS_SOURCE,SaxesParser);
  try{
   const executed=await executeXmlNodeMain({env,file:XML_CONTAINS_SOURCE,blocks:[...blocks,...(fault?[{inline:fault}]:[])],harness,waitCompletion});
   assert.equal(executed.results.length,8);assert.ok(executed.results.every(row=>row.status===0));
   if(fault){assert.equal(executed.complete,null);assert.match(executed.errorMessage,/final assertion delivery/);}
   else{assert.equal(executed.complete.status,0);assert.equal(executed.nodeMain.initial.registrationRoot,true);assert.equal(executed.nodeMain.final.registrationRoot,true);assert.equal(executed.nodeMain.foreignErrorAssertion,'captured-failure');assert.equal(executed.nodeMain.callbackFailure,'captured-failure');}
  }finally{env.reset();}
  assert.deepEqual({TypeError,Array,Object,Function},originals);assert.equal(Object.hasOwn(globalThis,'document'),false);
 }
});
test('actual XML proof rejects dropped and swallowed callback failures',{skip:!process.env.WPT_ROOT},async()=>{
 const source=decodeXml(readFileSync(join(process.env.WPT_ROOT,XML_CONTAINS_SOURCE))),harness=readFileSync(join(process.env.WPT_ROOT,'resources/testharness.js'),'utf8'),blocks=scriptsForXml(source),{SaxesParser}=await import('saxes');
 const original=readFileSync(new URL('./npm-xml-node-main.mjs',import.meta.url),'utf8');
 for(const [find,replacement]of [["env.window.add_result_callback(row=>{","(()=>{})(row=>{"],["const assertFalse=env.window.assert_false;","const assertFalse=()=>{};"]]){
  assert.equal(original.split(find).length,2);
  const changed=original.replace(find,replacement).replace(/from '(\.[^']+)'/g,(_,path)=>`from '${new URL(path,import.meta.url).href}'`);
  const mutant=await import('data:text/javascript;base64,'+Buffer.from(changed).toString('base64'));
  const env=createXmlEnvironment(source,'application/xml','http://localhost/'+XML_CONTAINS_SOURCE,SaxesParser);
  try{const executed=await mutant.executeXmlNodeMain({env,file:XML_CONTAINS_SOURCE,blocks,harness,waitCompletion});assert.equal(executed.complete,null);assert.equal(executed.results.length,0);assert.match(executed.errorMessage,/failed callback/);}finally{env.reset();}
 }
});
