import {getObservableSupport} from '../../src/runtime/observable.mjs';
import {test} from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import {readFileSync,mkdtempSync,writeFileSync,mkdirSync,copyFileSync,rmSync} from 'node:fs';
import {join,dirname} from 'node:path';
import {tmpdir} from 'node:os';
import {spawnSync,execFileSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {createEnvironment} from './npm-conformance-runtime.mjs';
import {AUTHORED_VM_MODEL,AUTHORED_VM_SOURCES,expectsAuthoredVm,validAuthoredVm,measureAuthoredVm} from './npm-authored-host.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {preflightResource,prepareBatteryReport,summarizeBatteryReports} from './battery-run.mjs';
import {provisionalHost} from './battery-plan.mjs';
const root=process.env.WPT_ROOT,sha=value=>createHash('sha256').update(value).digest('hex');
const file='dom/nodes/Node-constants.html',resources={[file]:AUTHORED_VM_SOURCES[file]};
function context(env){const sandbox={};for(const key of env.globalKeys)if(typeof key==='string')try{sandbox[key]=env.window[key]}catch{}const ctx=vm.createContext(sandbox);ctx.window=ctx.self=ctx.globalThis=ctx;return ctx;}
test('all formerly unguarded frozen authored sources have exact source pins',()=>{
  const inventory=JSON.parse(readFileSync(new URL('../../docs/evidence/dom-conformance-v0.8.11/npm-classic-host-audit/routes.json',import.meta.url)));
  const unguarded=inventory.hosts.filter(row=>row.provisional===null);
  assert.equal(unguarded.length,197);
  assert.deepEqual(Object.keys(AUTHORED_VM_SOURCES).sort(),unguarded.map(row=>row.source).sort());
  for(const row of unguarded)assert.equal(AUTHORED_VM_SOURCES[row.source],row.preflight.resources[row.source],row.source);
});
test('authored receipt measures actual VM/native Window split without Error aliases',()=>{
  const env=createEnvironment('');try{
    const ctx=context(env);ctx.__authoredTopologyError='original';const proof=measureAuthoredVm(env,ctx,file,resources);
    assert.equal(ctx.__authoredTopologyError,'original');assert.equal(proof.runtimeErrorRealm,'foreign-to-vm');
    const row={file,resources,authoredHost:proof};assert.equal(validAuthoredVm(row),true);assert.equal(validWindowHost('npm',row),true);assert.equal(validWindowHost('browserEnv',row),false);
    assert.equal(expectsAuthoredVm('browserEnv',file),false);assert.equal(Object.keys(AUTHORED_VM_SOURCES).length,197);
    assert.equal(provisionalHost('npm',{script:'nodes-npm-authored-worker.mjs',args:[file]}),'npm-authored-split-vm-topology');
    assert.equal(validWindowHost('npm',{file,resources}),false);
    for(const key of Object.keys(proof)){const bad=structuredClone(row);delete bad.authoredHost[key];assert.equal(validWindowHost('npm',bad),false,key);}
    for(const mutate of [r=>r.variant='/'+file+'?x',r=>r.resources[file]='0'.repeat(64),r=>r.authoredHost.runtimeErrorRealm='vm',r=>r.authoredHost.documentDefaultViewIsGlobal=true,r=>r.authoredHost.model='npm-authored-split-vm-topology-v1',r=>r.authoredHost.model='npm-authored-split-vm-topology-v2']){const bad=structuredClone(row);mutate(bad);assert.equal(validWindowHost('npm',bad),false);}
    const falseGlobal=context(env);falseGlobal.window=falseGlobal.globalThis={};assert.throws(()=>measureAuthoredVm(env,falseGlobal,file,resources),/topology unverified/);
    const falseDocument=context(env),fakeDocument={};fakeDocument.defaultView={document:fakeDocument,Node:env.window.Node};falseDocument.document=fakeDocument;assert.throws(()=>measureAuthoredVm(env,falseDocument,file,resources),/document binding unverified/);
    ctx.TypeError=TypeError;assert.throws(()=>measureAuthoredVm(env,ctx,file,resources),/(?:topology|TypeError intrinsic) unverified/);
  }finally{env.reset();}
});
test('canonical and default scoped Nodes bind to the private document realm',()=>{
 for(const observable of getObservableSupport().available?[false,true]:[false]){
  const env=createEnvironment('',{observable});try{
   const proof=measureAuthoredVm(env,context(env),file,resources);
   assert.equal(proof.nodeConstructorFamily,observable?'window-scoped':'canonical');
   assert.equal(proof.nodeConstructorBinding,'private-creation-realm-certified-chain');
   assert.equal(validAuthoredVm({file,resources,authoredHost:proof}),true);
   assert.equal(validAuthoredVm({file,resources,authoredHost:{...proof,model:'npm-authored-split-vm-topology-v3'}}),false);
  }finally{env.reset();}
 }
});
test('scoped Node proof rejects borrowed constructors, aliases, dirty chains and getters',{skip:!getObservableSupport().available},()=>{
 const env=createEnvironment('',{observable:true}),other=createEnvironment('',{observable:true});
 const Constructor=env.window.Node,NodePrototype=Constructor.prototype,DocumentPrototype=Object.getPrototypeOf(env.document),nodeBinding=Object.getOwnPropertyDescriptor(env.window,'Node');
 try{
  const reject=()=>assert.throws(()=>measureAuthoredVm(env,context(env),file,resources),/document binding unverified/);
  const Fake=function Node(){};Fake.prototype=NodePrototype;env.window.Node=Fake;reject();
  let proxyHits=0;env.window.Node=new Proxy(Constructor,{getOwnPropertyDescriptor(){proxyHits++;throw Error('guest proxy');}});reject();assert.equal(proxyHits,0);
  env.window.Node=other.window.Node;reject();
  const foreign=other.window.Node,foreignParent=Object.getPrototypeOf(foreign),documentParent=Object.getPrototypeOf(DocumentPrototype);
  try{Object.setPrototypeOf(foreign,env.window.EventTarget);Object.setPrototypeOf(DocumentPrototype,foreign.prototype);reject();}
  finally{Object.setPrototypeOf(foreign,foreignParent);Object.setPrototypeOf(DocumentPrototype,documentParent);}
  Object.defineProperty(env.window,'Node',nodeBinding);
  for(const prototype of [NodePrototype,DocumentPrototype]){
   try{Object.defineProperty(prototype,'__authoredTamper',{value:true,configurable:true});reject();}
   finally{delete prototype.__authoredTamper;}
  }
  const ctx=context(env);let getterHits=0;
  try{Object.defineProperty(env.window,'Node',{configurable:true,get(){getterHits++;return Constructor;}});assert.throws(()=>measureAuthoredVm(env,ctx,file,resources),/document binding unverified/);assert.equal(getterHits,0);}
  finally{Object.defineProperty(env.window,'Node',nodeBinding);}
  Object.defineProperty(ctx,'Node',{configurable:true,get(){getterHits++;return Constructor;}});assert.throws(()=>measureAuthoredVm(env,ctx,file,resources),/document binding unverified/);assert.equal(getterHits,0);
  const realDocumentBinding=Object.getOwnPropertyDescriptor(env.window,'document'),element=env.document.createElement('main');let documentGetterHits=0;
  try{
   Object.defineProperty(element,'defaultView',{configurable:true,get(){documentGetterHits++;return env.window;}});
   env.window.document=element;
   const impostor={...env,document:element};
   assert.throws(()=>measureAuthoredVm(impostor,context(impostor),file,resources),/document binding unverified/);
   assert.equal(documentGetterHits,0);
  }finally{Object.defineProperty(env.window,'document',realDocumentBinding);}
  for(const slot of ['context','constructor']){
   const poisonedContext=context(env),constructorDescriptor=Object.getOwnPropertyDescriptor(NodePrototype,'constructor');let poisonHits=0;
   try{
    Object.defineProperty(slot==='context'?poisonedContext:NodePrototype,slot==='context'?'Node':'constructor',{configurable:true,get(){throw Error('guest getter ran');}});
    Object.defineProperty(Object.prototype,'value',{configurable:true,get(){poisonHits++;return Constructor;}});
    assert.throws(()=>measureAuthoredVm(env,poisonedContext,file,resources),/document binding unverified/);
    assert.equal(poisonHits,0);
   }finally{delete Object.prototype.value;Object.defineProperty(NodePrototype,'constructor',constructorDescriptor);}
  }
  assert.equal(measureAuthoredVm(env,context(env),file,resources).nodeConstructorFamily,'window-scoped');
 }finally{Object.defineProperty(env.window,'Node',nodeBinding);env.reset();other.reset();}
});
test('a same-source foreign private getter fails even before canonical capture',async()=>{
  const env=createEnvironment(''),prototype=env.window.Event.prototype,original=Object.getOwnPropertyDescriptor(prototype,'target');
  try{
    const Fake=class {#target=null;get target() { return this.#target; }};
    Object.defineProperty(prototype,'target',{...Object.getOwnPropertyDescriptor(Fake.prototype,'target'),enumerable:true});
    const isolated=await import('./runtime-event-error-proof.mjs?forged-before-capture');
    assert.throws(()=>isolated.runtimeEventBrandError(env.window),/valid receiver unverified/);
  }finally{Object.defineProperty(prototype,'target',original);env.reset();}
});
test('constructor aliases before capture cannot certify the runtime intrinsic',async()=>{
  const env=createEnvironment(''),Native=globalThis.TypeError,original=Object.getOwnPropertyDescriptor(Native.prototype,'constructor');
  try{
    const Foreign=vm.runInNewContext('TypeError'),Script=function TypeError(){};Script.prototype=Native.prototype;
    for(const [name,alias] of [['foreign',Foreign],['proxy',new Proxy(Native,{})],['script',Script],['deleted',undefined]]){
      try{
        if(alias===undefined)delete Native.prototype.constructor;
        else{Object.defineProperty(Native.prototype,'constructor',{...original,value:alias});globalThis.TypeError=alias;}
        const isolated=await import('./runtime-event-error-proof.mjs?before-capture-'+name);
        assert.throws(()=>isolated.runtimeEventBrandError(env.window),/runtime TypeError intrinsic unverified/,name);
      }finally{Object.defineProperty(Native.prototype,'constructor',original);globalThis.TypeError=Native;}
    }
  }finally{Object.defineProperty(Native.prototype,'constructor',original);globalThis.TypeError=Native;env.reset();}
});
test('authored receipt remains provisional in ingestion and totals',()=>{
  const env=createEnvironment('');try{
    const row={source:file,url:'/'+file,type:'testharness'},authoredHost=measureAuthoredVm(env,context(env),file,resources);
    for(const status of [0,1]){
      const report={file,resources,authoredHost,results:[{name:'unit only',status}],complete:{status:0}};
      const prepared=prepareBatteryReport(report,'npm',row,resources,true);assert.equal(prepared.outcome,'complete');
      const totals=summarizeBatteryReports([row],[prepared],'npm');assert.equal(totals.pass,0);assert.equal(totals.fail,0);
      assert.equal(totals.windowHostPass,status===0?1:0);assert.equal(totals.windowHostFail,status===1?1:0);
      delete report.authoredHost;assert.equal(prepareBatteryReport(report,'npm',row,resources,true).outcome,'harness-error');
    }
  }finally{env.reset();}
});
function run(root,file,resources,preload){
  const child=spawnSync(process.execPath,[...(preload?['--import',preload]:[]),'harness/dom-wpt/worker.mjs',root,file,JSON.stringify(resources)],{encoding:'utf8',timeout:15000,maxBuffer:16000000});
  return {child,report:child.status===0?JSON.parse(child.stdout):null};
}
function resourcesFor(root,file){const result=preflightResource(root,{source:file,url:'/'+file,type:'testharness'},'npm',new Set());assert.equal(result.status,'ready',result.reason);return result.resources;}
test('real authored results retain original arrays and meaningful npm failures',{skip:!root,timeout:60000},()=>{
  const dir=mkdtempSync(join(tmpdir(),'npm-authored-topology-'));
  try{
    const baseline=join(dir,'baseline.mjs'),baseSource=execFileSync('git',['show','89f69a83d:harness/dom-wpt/worker.mjs'],{encoding:'utf8'});
    // Relocate only relative imports in the old controller; WPT bytes stay exact.
    writeFileSync(baseline,baseSource.replace(/from '(\.\.?\/[^']+)'/g,(_,name)=>'from '+JSON.stringify(new URL(name,new URL('./worker.mjs',import.meta.url)).href)));
    const healthyByFile=new Map();
    for(const target of [file,'dom/nodes/Document-createTextNode.html','dom/nodes/ParentNode-children.html','dom/collections/HTMLCollection-as-prototype.html','dom/collections/HTMLCollection-live-item-removal.html','dom/collections/namednodemap-supported-property-names.html','dom/traversal/TreeWalker-walking-outside-a-tree.html','dom/traversal/NodeIterator-removal-during-filtering.html']){
      const expected=resourcesFor(root,target),old=spawnSync(process.execPath,[baseline,root,target,JSON.stringify(expected)],{encoding:'utf8',timeout:15000,maxBuffer:16000000});assert.equal(old.status,0,old.stderr);
      const {child,report}=run(root,target,expected);assert.equal(child.status,0,child.stderr);const original=JSON.parse(old.stdout);
      assert.deepEqual(report.results,original.results,target);assert.deepEqual(report.complete,original.complete,target);
      if(target==='dom/collections/HTMLCollection-as-prototype.html'){assert.equal(validAuthoredVm(report),false,target);assert.equal(validWindowHost('npm',report),false,'old direct VM route cannot certify moved collection source');}
      else assert.equal(validAuthoredVm(report),true,target);
      healthyByFile.set(target,report);
      console.log('authored-original-result-control '+JSON.stringify({file:target,rows:report.results.length,failures:report.results.filter(row=>row.status===1).length,resultSha256:sha(JSON.stringify([report.results,report.complete])),baselineSha256:sha(JSON.stringify([original.results,original.complete]))}));
    }
    const runtime=new URL('../../src/runtime/index.mjs',import.meta.url).href;
    for(const [target,patch] of [
      ['dom/nodes/Document-createTextNode.html',`import {Document} from ${JSON.stringify(runtime)};Document.prototype.createTextNode=function(data){return this.createComment(data)}`],
      ['dom/traversal/TreeWalker-walking-outside-a-tree.html',`import {createEnvironment} from ${JSON.stringify(runtime)};const env=createEnvironment('');env.window.TreeWalker.prototype.nextNode=function(){return null};env.reset();`],
    ]){
      const preload=join(dir,'fault.mjs');writeFileSync(preload,patch);const {child,report}=run(root,target,resourcesFor(root,target),preload);assert.equal(child.status,0,child.stderr);const prior=new Map(healthyByFile.get(target).results.map(row=>[row.name,row.status]));const changed=report.results.filter(row=>row.status===1&&prior.get(row.name)===0);assert.ok(changed.length,target+' must turn a healthy assertion into a failure');assert.equal(validAuthoredVm(report),true,target);console.log('authored-native-fault-control '+JSON.stringify({file:target,healthyToFailed:changed.map(row=>row.name)}));
    }
    for(const patch of [
      `import vm from 'node:vm';const run=vm.runInContext;vm.runInContext=function(source,ctx,options){if(options?.filename==='npm-authored-topology.js')ctx.TypeError=TypeError;return Reflect.apply(run,this,arguments)}`,
      `import vm from 'node:vm';globalThis.TypeError=vm.runInNewContext('TypeError');`,
      `import vm from 'node:vm';const run=vm.runInContext;vm.runInContext=function(source,ctx,options){if(options?.filename==='npm-authored-topology.js'){ctx.TypeError=TypeError;Object.defineProperty(TypeError,Symbol.hasInstance,{value:()=>false,configurable:true})}return Reflect.apply(run,this,arguments)}`,
      `import vm from 'node:vm';const run=vm.runInContext;vm.runInContext=function(source,ctx,options){if(options?.filename==='npm-authored-topology.js')ctx.window={};return Reflect.apply(run,this,arguments)}`,
      `import vm from 'node:vm';const run=vm.runInContext;vm.runInContext=function(source,ctx,options){if(options?.filename==='npm-authored-topology.js')ctx.window=ctx.globalThis={};return Reflect.apply(run,this,arguments)}`,
      `import vm from 'node:vm';const run=vm.runInContext;vm.runInContext=function(source,ctx,options){if(options?.filename==='npm-authored-topology.js'){ctx.globalThis={}}return Reflect.apply(run,this,arguments)}`,
      `import vm from 'node:vm';const run=vm.runInContext;vm.runInContext=function(source,ctx,options){if(options?.filename==='npm-authored-topology.js'){const fake={};fake.defaultView={document:fake,Node:ctx.Node};ctx.document=fake}return Reflect.apply(run,this,arguments)}`,
      `import vm from 'node:vm';const run=vm.runInContext;vm.runInContext=function(source,ctx,options){if(options?.filename==='npm-authored-topology.js')source='{const fake={};fake.defaultView={document:fake,Node};let document=fake;'+source+'}';return Reflect.apply(run,this,[source,ctx,options])}`,
      `import vm from 'node:vm';const run=vm.runInContext;vm.runInContext=function(source,ctx,options){if(options?.filename==='npm-authored-topology.js'){ctx.Node=undefined;ctx.document.defaultView.Node=undefined}return Reflect.apply(run,this,arguments)}`,
      `import {Event} from ${JSON.stringify(runtime)};Object.defineProperty(Event.prototype,'target',{configurable:true,get(){return null}});`,
      `import {Event} from ${JSON.stringify(runtime)};delete Event.prototype.target;`,
      `import {Event} from ${JSON.stringify(runtime)};Object.defineProperty(Event.prototype,'target',{configurable:true,get(){throw new TypeError('forged')}});`,
      `import {Event} from ${JSON.stringify(runtime)};const Fake=class {#target=null;get target() { return this.#target; }};Object.defineProperty(Event.prototype,'target',{...Object.getOwnPropertyDescriptor(Fake.prototype,'target'),enumerable:true});`,
    ]){
      const preload=join(dir,'bad-topology.mjs');writeFileSync(preload,`await import(${JSON.stringify(new URL('./cohorts/npm-window-events.mjs',import.meta.url).href)});\n`+patch);const {child}=run(root,file,resourcesFor(root,file),preload);assert.notEqual(child.status,0);assert.match(child.stderr,/(?:authored VM (?:topology|TypeError intrinsic) unverified|authored runtime document binding unverified|runtime (?:Event|TypeError).*unverified)/);
    }
    const target='dom/traversal/TreeWalker-walking-outside-a-tree.html',expected=resourcesFor(root,target),copy=join(dir,'changed');
    for(const name of Object.keys(expected)){const path=join(copy,name);mkdirSync(dirname(path),{recursive:true});copyFileSync(join(root,name),path);}
    const changed=readFileSync(join(copy,target),'utf8')+'\n ';writeFileSync(join(copy,target),changed);expected[target]=sha(changed);
    const {child}=run(copy,target,expected);assert.notEqual(child.status,0);assert.match(child.stderr,/authored VM topology unverified/);
  }finally{rmSync(dir,{recursive:true,force:true});}
});
