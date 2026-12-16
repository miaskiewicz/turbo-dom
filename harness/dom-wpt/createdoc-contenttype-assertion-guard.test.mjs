import {test,after} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdtempSync,mkdirSync,rmSync,cpSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,dirname} from 'node:path';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';
import {EXACT_VM_ASSERTION_SOURCES,requiresExactVmAssertion,validExactVmAssertionResources,validExactVmAssertionEvidence} from './npm-exact-vm-assertion-guard.mjs';
import {ASSERTION_DELIVERY_MODEL,ASSERTION_CAPTURE_SHA256,ASSERTION_FAILURES,ASSERTION_HARNESS_SHA256,validAssertionDelivery} from './assertion-delivery-proof.mjs';
import {AUTHORED_VM_MODEL,validAuthoredVm} from './npm-authored-host.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {prepareBatteryReport} from './battery-run.mjs';
import {runWorker} from './worker-process.mjs';
import {validModeEvidence} from './conformance-mode.mjs';
import {CREATE_DOCUMENT as NODE_MAIN_DOCUMENT_SOURCE} from './cohorts/create-document.mjs';
const file='dom/nodes/Document-contentType/contentType/createDocument.html',variant='/'+file;
const root=process.env.WPT_TEST_ROOT??process.env.WPT_ROOT,records=[];
const resources={[file]:'214c832f5fbad387d8b37082194ca3264690bfbedf8ff035ecf89046a454d46f','resources/testharness.js':ASSERTION_HARNESS_SHA256,'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae'};
const name="document.implementation.createDocument: document.contentType === 'application/xhtml+xml'";
const hash=value=>createHash('sha256').update(value).digest('hex');
after(()=>{if(process.env.WPT_CREATEDOC_ASSERTION_OUTPUT){mkdirSync(process.env.WPT_CREATEDOC_ASSERTION_OUTPUT,{recursive:true});writeFileSync(join(process.env.WPT_CREATEDOC_ASSERTION_OUTPUT,'controls.json'),JSON.stringify(records,null,2),{flag:'wx'});}});
function unitReceipt(){return {model:ASSERTION_DELIVERY_MODEL,captureSha256:ASSERTION_CAPTURE_SHA256,engineRoots:true,assertionRoot:true,registrationRoot:true,observations:ASSERTION_FAILURES.map(({name,message})=>({name,message,callable:true,identityMatches:true,threw:true,assertionPrototypeMatches:true}))};}
// Consumer mock only. Actual VM/DOM evidence is measured by execute() below.
function unitReport(){return {file,variant,resources:{...resources},results:[{name,status:0,message:null}],complete:{status:0},assertionHost:unitReceipt(),authoredHost:{model:AUTHORED_VM_MODEL,measurementBoundary:'before-first-script',sourceSha256:resources[file],windowIsGlobal:true,globalThisIsGlobal:true,documentDefaultViewIsGlobal:false,runtimeDocumentMatches:true,nodeConstructorMatches:true,nodeConstructorBinding:'private-creation-realm-certified-chain',nodeConstructorFamily:'canonical',runtimeErrorRealm:'foreign-to-vm',vmTypeErrorIntrinsic:'engine-prototype-checked'}};}

test('exact createDocument receipt rejects stale proof and missing rows without filtering statuses',()=>{
 const good=unitReport();assert.equal(requiresExactVmAssertion(file),true);assert.equal(validExactVmAssertionResources(file,resources),true);assert.equal(validAuthoredVm(good),true);assert.equal(validWindowHost('npm',good),true);
 assert.equal(Object.isFrozen(EXACT_VM_ASSERTION_SOURCES[file]),true);assert.equal(Object.isFrozen(EXACT_VM_ASSERTION_SOURCES[file].names),true);
 for(const status of [0,1,2,3,4])assert.equal(validExactVmAssertionEvidence({...good,results:[{name,status,message:'raw status unchanged'}]}),true);
 for(const mutate of [r=>delete r.assertionHost,r=>r.assertionHost.captureSha256='stale',r=>r.assertionHost.engineRoots=false,r=>r.assertionHost.registrationRoot=false,r=>r.assertionHost.observations[0].identityMatches=false,r=>r.assertionHost.observations[0].threw=false,r=>r.variant+='?bad',r=>r.resources.extra='forged',r=>r.resources[file]='forged',r=>r.results[0].name='foreign',r=>r.results.push(r.results[0]),r=>r.results=[]]){
  const bad=structuredClone(good);mutate(bad);assert.equal(validExactVmAssertionEvidence(bad),false);assert.equal(validWindowHost('npm',bad),false);
  const prepared=prepareBatteryReport(bad,'npm',{source:file,url:variant,type:'testharness'},resources,true);assert.equal(prepared.outcome,'harness-error');assert.deepEqual(prepared.results,bad.results);
 }
 const malformed={...good,results:[null]};assert.equal(validExactVmAssertionEvidence(malformed),false);assert.equal(validWindowHost('npm',malformed),false);
 assert.notEqual(file,NODE_MAIN_DOCUMENT_SOURCE);assert.equal(requiresExactVmAssertion(NODE_MAIN_DOCUMENT_SOURCE),false);
 assert.equal(requiresExactVmAssertion('dom/unclaimed.html'),false);
});
function faultSource(operation){return `import vm from 'node:vm';
const file=${JSON.stringify(file)},operation=${JSON.stringify(operation)},run=vm.runInContext,main=vm.runInThisContext,compile=vm.compileFunction,stringify=JSON.stringify;
const state={applied:0,assertCalls:0,registrationCalls:0,factoryCalls:0,privateTopHookCalls:0,outputCalls:0,actualContext:false,targetVmCalls:0,targetMainCalls:0,harnessParsingContextIsVm:false};
function apply(context){
 if(!vm.isContext(context))throw Error('createDocument fault missed actual VM');state.actualContext=true;state.contextIsDocumentWindow=context===context.document.defaultView;state.objectIsNodeMain=Reflect.apply(run,vm,['Object',context,{filename:'createdoc-root-object-control.js'}])===Object;state.rootFlags=Reflect.apply(run,vm,['({root:this===globalThis,window:this===window,self:this===self,document:document===window.document})',context,{filename:'createdoc-root-flags-control.js'}]);if(state.applied)return;state.applied++;
 if(operation==='late-assert'||operation==='early-assert'||operation==='hidden-content-type'||operation==='prototype-poison')context.assert_equals=function(){state.assertCalls++};
 if(operation==='registration'){const original=context.test;context.test=function(body,...args){state.registrationCalls++;return Reflect.apply(original,this,[()=>{},...args])};}
 if(operation==='content-type'||operation==='hidden-content-type'){const impl=context.document.implementation,original=impl.createDocument;impl.createDocument=function(namespace,qualifiedName,doctype){state.factoryCalls++;const doc=Reflect.apply(original,this,['http://www.w3.org/2000/svg',qualifiedName,doctype]);state.contentType=doc.contentType;state.genuineDocument=doc.createElement('x').ownerDocument===doc;return doc;};}
 if(operation==='prototype-poison'){context.__createdocJsonHit=()=>{state.privateTopHookCalls++};Reflect.apply(run,vm,[${JSON.stringify("Event.constructor('return Object')().prototype.toJSON=function(){if(this.file==="+JSON.stringify(file)+"&&this.assertionHost){__createdocJsonHit();throw Error('private report used guest toJSON')}return this}")},context,{filename:'createdoc-private-control.js'}]);}
}
vm.runInContext=function(source,context,options){if(options?.filename===file){state.targetVmCalls++;state.actualContext=vm.isContext(context);if(operation!=='early-assert'&&operation!=='output-drop')apply(context);}return Reflect.apply(run,this,[source,context,options]);};
vm.runInThisContext=function(source,options){if(options?.filename===file)state.targetMainCalls++;return Reflect.apply(main,this,[source,options]);};
vm.compileFunction=function(source,parameters,options){if(options?.filename==='resources/testharness.js')state.harnessParsingContextIsVm=vm.isContext(options.parsingContext);const fn=Reflect.apply(compile,this,[source,parameters,options]);if(operation!=='early-assert'||options?.filename!=='resources/testharness.js')return fn;return function(...args){const result=Reflect.apply(fn,this,args);apply(options.parsingContext);return result;};};
if(operation==='output-drop'){const write=process.stdout.write;process.stdout.write=function(text,...args){if(typeof text==='string'&&text.startsWith('{')){const row=JSON.parse(text);if(row.file===file&&row.assertionHost){state.applied++;state.outputCalls++;state.originalRows=row.results.map(row=>({name:row.name,status:row.status}));row.results=[];text=stringify(row);}}return Reflect.apply(write,this,[text,...args]);};}
process.on('exit',()=>process.stderr.write('CREATEDOC_CONTROL '+stringify(state)+'\\n'));
`;}
async function execute(mode,operation,base=root,expected=resources,expectMode=true){
 const dir=mkdtempSync(join(tmpdir(),'createdoc-assertion-'));let preload,preloadSource;
 try {
  if(operation){preload=join(dir,'control.mjs');preloadSource=faultSource(operation);writeFileSync(preload,preloadSource);}
  const env={TURBO_DOM_WPT_CONFORMANCE:mode,NODE_OPTIONS:preload?'--import='+pathToFileURL(preload).href:''};
  const args=[base,file,JSON.stringify(expected)],run=await runWorker(new URL('./nodes-npm-authored-worker.mjs',import.meta.url).pathname,args,{env,timeout:15000});
  assert.equal(run.status,0,run.stderr);const observed=JSON.parse(run.stdout);assert.equal(validModeEvidence(run.execution,'npm',mode),expectMode);
  const witness=operation?JSON.parse(run.stderr.trim().split('CREATEDOC_CONTROL ')[1]):null;
  records.push({mode,operation:operation??null,preloadSource:preloadSource??null,preloadSha256:preloadSource?hash(preloadSource):null,args,env,expectedResources:expected,run,observed,witness});
  return {observed,witness};
 }finally{rmSync(dir,{recursive:true,force:true});}
}
test('createDocument original helper pins reject caller-refreshed closures',{skip:!root},async()=>{
 const dir=mkdtempSync(join(tmpdir(),'createdoc-pins-'));
 try {
  for(const path of Object.keys(resources)){mkdirSync(dirname(join(dir,path)),{recursive:true});cpSync(join(root,path),join(dir,path));}
  const path='resources/testharness.js';writeFileSync(join(dir,path),'\n// private changed helper',{flag:'a'});
  const changed={...resources,[path]:hash(readFileSync(join(dir,path)))};assert.equal(validExactVmAssertionResources(file,changed),false);
  const {observed}=await execute('chrome-158',null,dir,changed,false);assert.equal(observed.outcome,'unsupported');assert.deepEqual(observed.results,[]);
 }finally{rmSync(dir,{recursive:true,force:true});}
});
for(const mode of ['chrome-158','spec'])test('genuine createDocument VM controls preserve raw rows and product failures in '+mode,{skip:!root},async()=>{
 const {observed:baseline,witness:roots}=await execute(mode,'root-witness');assert.equal(roots.actualContext,true);assert.equal(roots.targetVmCalls,1);assert.equal(roots.targetMainCalls,0);assert.equal(roots.harnessParsingContextIsVm,true);assert.equal(roots.contextIsDocumentWindow,false);assert.equal(roots.objectIsNodeMain,false);assert.deepEqual(roots.rootFlags,{root:true,window:true,self:true,document:true});assert.equal(validAssertionDelivery(baseline.assertionHost),true);assert.equal(baseline.complete.status,0);assert.deepEqual(baseline.results,[{name,status:0,message:null}]);assert.equal(validWindowHost('npm',baseline),true);
 for(const operation of ['late-assert','hidden-content-type','registration','prototype-poison']){
  const {observed,witness}=await execute(mode,operation);assert.equal(witness.applied,1);assert.equal(witness.actualContext,true);
  assert.equal(operation==='registration'?witness.registrationCalls:witness.assertCalls,1);
  if(operation==='hidden-content-type'){assert.equal(witness.factoryCalls,1);assert.equal(witness.genuineDocument,true);assert.equal(witness.contentType,'image/svg+xml');}
  if(operation==='prototype-poison')assert.equal(witness.privateTopHookCalls,0);
  assert.equal(observed.outcome,'harness-error');assert.equal(observed.reason,'exact VM canonical assertion proof failed after fixture');assert.equal(observed.complete,null);assert.equal(observed.originalComplete.status,0);assert.deepEqual(observed.results,baseline.results);assert.equal(validWindowHost('npm',observed),false);
  const prepared=prepareBatteryReport(observed,'npm',{source:file,url:variant,type:'testharness'},resources,true);assert.equal(prepared.outcome,'harness-error');assert.deepEqual(prepared.results,baseline.results);
 }
 const {observed:early,witness:earlyHit}=await execute(mode,'early-assert');assert.equal(earlyHit.applied,1);assert.equal(earlyHit.actualContext,true);assert.equal(earlyHit.assertCalls,0);assert.equal(early.outcome,'harness-error');assert.deepEqual(early.results,[]);assert.match(early.reason,/before fixture/);
 const {observed:failed,witness:factoryHit}=await execute(mode,'content-type');assert.equal(factoryHit.factoryCalls,1);assert.equal(factoryHit.genuineDocument,true);assert.equal(factoryHit.contentType,'image/svg+xml');assert.equal(failed.complete.status,0);assert.equal(failed.results.length,1);assert.equal(failed.results[0].status,1);assert.match(failed.results[0].message,/image\/svg\+xml/);assert.equal(validWindowHost('npm',failed),true);assert.equal(prepareBatteryReport(failed,'npm',{source:file,url:variant,type:'testharness'},resources,true).outcome,'complete');
 const {observed:dropped,witness:dropHit}=await execute(mode,'output-drop');assert.equal(dropHit.applied,1);assert.equal(dropHit.outputCalls,1);assert.equal(dropHit.actualContext,true);assert.deepEqual(dropHit.originalRows,[{name,status:0}]);assert.equal(dropped.complete.status,0);assert.equal(validAssertionDelivery(dropped.assertionHost),true);assert.equal(validAuthoredVm(dropped),true);assert.deepEqual(dropped.results,[]);assert.equal(validWindowHost('npm',dropped),false);assert.equal(prepareBatteryReport(dropped,'npm',{source:file,url:variant,type:'testharness'},resources,true).outcome,'harness-error');
});
