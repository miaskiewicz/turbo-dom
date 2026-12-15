import {chromeDeliveryFixture} from './test-support/chrome-delivery-fixture.mjs';
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {readFileSync,writeFileSync,mkdirSync,mkdtempSync,rmSync} from 'node:fs';
import {join,dirname} from 'node:path';
import {tmpdir} from 'node:os';
import {pathToFileURL} from 'node:url';
import {dispatch} from './dispatch.mjs';
import {provisionalHost} from './battery-plan.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {expectsVirtualClock} from './virtual-clock-evidence.mjs';
import {workerRequiresResources} from './battery-run.mjs';
import {SAME_REALM_OBSERVABLE_SOURCES,observableEvidence,validObservableResources,validObservableEvidence,observableExecutedSourceSha256} from './npm-observable-same-realm.mjs';
import {SAME_REALM_HARNESS,SAME_REALM_REPORTER} from './npm-event-same-realm.mjs';
const files=Object.keys(SAME_REALM_OBSERVABLE_SOURCES);
const resources=file=>({[file]:SAME_REALM_OBSERVABLE_SOURCES[file].sha256,'resources/testharness.js':SAME_REALM_HARNESS,'resources/testharnessreport.js':SAME_REALM_REPORTER});
const variant=file=>'/'+file.replace(/\.js$/,'.html');
const integration=process.env.OBSERVABLE_INTEGRATION_ROOT,root=process.env.WPT_TEST_ROOT;
const enabled=!!integration&&!!root;
const integrationFiles=['npm-observable-same-realm.mjs','npm-event-same-realm-worker.mjs','dispatch.mjs','battery-plan.mjs','virtual-clock-evidence.mjs','cohorts/npm-window-events.mjs'];
function execute(file,expected=resources(file),extraEnv={},wpt=root,runtime=integration) {
  for(const name of integrationFiles) assert.deepEqual(readFileSync(join(runtime,'harness/dom-wpt',name)),readFileSync(new URL(name,import.meta.url)),name);
  const child=spawnSync(process.execPath,[join(runtime,'harness/dom-wpt/npm-event-same-realm-worker.mjs'),wpt,file,JSON.stringify(expected)],{encoding:'utf8',timeout:15000,maxBuffer:4_000_000,env:{...process.env,...extraEnv}});
  assert.equal(child.status,0,child.stderr||String(child.error));const report=JSON.parse(child.stdout);Object.defineProperty(report,'workerStderr',{value:child.stderr});return report;
}

test('14 exact Observable Window routes require real-task same-realm evidence',()=>{
  assert.equal(validObservableEvidence({file:'unknown',clock:'node-real',outputSuppressed:true,windowHost:observableEvidence(files[0])}),false);
  assert.equal(files.length,14);assert.equal(files.reduce((n,f)=>n+SAME_REALM_OBSERVABLE_SOURCES[f].count,0),86);
  for(const file of files) {
    const row={source:file,url:variant(file),support:{npm:'reviewed'}};
    const route=dispatch(row,'npm',{});
    assert.equal(route.script,'npm-event-same-realm-worker.mjs');assert.equal(workerRequiresResources(route.script,row),true);
    assert.equal(provisionalHost('npm',route),'node-main-realm-observable');assert.equal(expectsVirtualClock('npm',file),false);
    for(const url of [variant(file)+'?x=1',variant(file)+'#x',variant(file).replace('.html','.worker.html')])assert.equal(dispatch({...row,url},'npm',{}),null);
    assert.equal(validObservableResources(file,resources(file)),true);
    for(const key of Object.keys(resources(file)))assert.equal(validObservableResources(file,{...resources(file),[key]:'bad'}),false);
    assert.equal(validObservableResources(file,{...resources(file),extra:'bad'}),false);
    const report={file,clock:'node-real',outputSuppressed:true,executedSourceSha256:observableExecutedSourceSha256(file),windowHost:observableEvidence(file)};
    assert.equal(validObservableEvidence(report),true);assert.equal(validWindowHost('npm',report),true);
    for(const outputSuppressed of [undefined,false,null,'true'])assert.equal(validWindowHost('npm',{...report,outputSuppressed}),false);
    assert.equal(validWindowHost('npm',{...report,executedSourceSha256:'bad'}),false);
    for(const key of Object.keys(report.windowHost)){const altered={...report,windowHost:{...report.windowHost}};delete altered.windowHost[key];assert.equal(validWindowHost('npm',altered),false,key);}
    for(const clock of [undefined,'virtual','real'])assert.equal(validWindowHost('npm',{...report,clock}),false);
    assert.equal(validWindowHost('npm',{file,clock:'virtual'}),false);
  }
});

test('all 14 pinned WPT sources execute with reviewed callback guards',{skip:!enabled},()=>{
  for(const file of files){const report=execute(file);assert.equal(report.complete.status,0,file);assert.equal(report.results.length,SAME_REALM_OBSERVABLE_SOURCES[file].count);assert.ok(report.results.every(row=>row.status===0),JSON.stringify(report));assert.equal(validObservableEvidence(report),true);}
});

test('original fixture and both harness resources reject changed pinned bytes',{skip:!enabled},()=>{
 const dir=mkdtempSync(join(tmpdir(),'observable-realm-drift-')),file=files[0],expected=resources(file);
 try{
  for(const name of Object.keys(expected)){mkdirSync(dirname(join(dir,name)),{recursive:true});writeFileSync(join(dir,name),readFileSync(join(root,name)));}
  for(const name of Object.keys(expected)){
   const original=readFileSync(join(dir,name));writeFileSync(join(dir,name),Buffer.concat([original,Buffer.from(' ')]));
   const changed={...expected,[name]:createHash('sha256').update(readFileSync(join(dir,name))).digest('hex')};
   const report=execute(file,changed,{},dir);assert.equal(report.outcome,'unsupported');assert.deepEqual(report.results,[]);writeFileSync(join(dir,name),original);
  }
 }finally{rmSync(dir,{recursive:true,force:true})}
});

test('foreign-error and listener assertions cannot be dropped or turned into passes',{skip:!enabled},()=>{
 const dir=mkdtempSync(join(tmpdir(),'observable-realm-negative-')),preload=join(dir,'preload.mjs'),file=files[0];
 const cases=[
  ["if(options?.filename==='same-realm-sentinels.js')return",'assertion proof'],
  ["if(options?.filename==='same-realm-sentinels.js')code='globalThis.assert_throws_js=()=>{};'+code",'assertion proof'],
  ["if(options?.filename==='observable-range-sentinel.js')return",'RangeError assertion proof'],
  ["if(options?.filename==='same-realm-listener-sentinel.js')return",'listener proof'],
  ["if(options?.filename==='observable-listener-sentinel.js')return",'Observable listener proof'],
 ];
 try{
  for(const [patch,reason] of cases){writeFileSync(preload,`import vm from 'node:vm';const old=vm.runInThisContext;vm.runInThisContext=function(code,options){${patch};return Reflect.apply(old,this,[code,options])};`);const report=execute(file,resources(file),{NODE_OPTIONS:'--import='+pathToFileURL(preload).href});assert.equal(report.outcome,'unsupported');assert.match(report.reason,new RegExp(reason));assert.deepEqual(report.results,[]);}
 }finally{rmSync(dir,{recursive:true,force:true})}
});

test('subtest loss and extra rows fail exact inventory; real product failures remain visible',{skip:!enabled},()=>{
 const dir=mkdtempSync(join(tmpdir(),'observable-realm-inventory-')),preload=join(dir,'preload.mjs'),file=files[0];
 try{
  for(const patch of ["code=code.replace('test(', 'void(')","code+=`test(()=>{},'extra-observable-row');`"]){writeFileSync(preload,`import vm from 'node:vm';const old=vm.runInThisContext;vm.runInThisContext=function(code,options){if(options?.filename===${JSON.stringify(file)}){${patch}};return Reflect.apply(old,this,[code,options])};`);const report=execute(file,resources(file),{NODE_OPTIONS:'--import='+pathToFileURL(preload).href});assert.equal(report.outcome,'harness-error');assert.match(report.reason,/inventory mismatch/);}
  const map='dom/observable/tentative/observable-map.any.js';
  writeFileSync(preload,`import vm from 'node:vm';const old=vm.runInThisContext;vm.runInThisContext=function(code,options){if(options?.filename===${JSON.stringify(map)})code='Observable.prototype.map=function(){return Observable.from([])};'+code;return Reflect.apply(old,this,[code,options])};`);
  const report=execute(map,resources(map),{NODE_OPTIONS:'--import='+pathToFileURL(preload).href});assert.equal(report.complete.status,0);assert.ok(report.results.some(row=>row.status===1));assert.equal(validObservableEvidence(report),true);
 }finally{rmSync(dir,{recursive:true,force:true})}
});

test('old split-VM reports fail closed in comparator, oracle and coverage',async()=>{
 const{compareBattery}=await import('./battery-compare.mjs');const{failureOracle}=await import('./failure-oracle.mjs');const{applyRuntimeReports}=await import('./uncovered-report.mjs');const{WPT_REVISION}=await import('./official-manifest.mjs');
 for(const file of files){const url=variant(file),row={source:file,url,type:'testharness'},closure=resources(file),base={file,variant:url,type:'testharness',outcome:'complete',complete:{status:0},resources:closure,results:[{name:'pass',status:0},{name:'fail',status:1,message:'genuine failure'}]};
 const make=(engine,report)=>({engine,scope:'dom',revision:WPT_REVISION,implementation:'a',sourceState:{trackedDiffSha256:'d'.repeat(64)},binaryHashes:engine==='chrome'?{chrome:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'}:{},totals:{fail:0,windowHostFail:1},reports:[engine==='chrome'?chromeDeliveryFixture(report):report]});
 const chrome=make('chrome',{...base,browserVersion:'158.0.8127.88',results:base.results.map(row=>({...row,status:0}))}),expected=new Map(['npm','browserEnv','chrome'].map(engine=>[`${engine}\0${file}\0${url}`,closure]));
 for(const changed of [{clock:'virtual'},{clock:'node-real',windowHost:{model:'observable-map-guard',assertion:'subscriber-step-and-count-v1'}}]){const candidate=make('npm',{...base,...changed});assert.equal(compareBattery(candidate,chrome).variants[0].outcome,'uncomparable');assert.equal(failureOracle(candidate,chrome).failures[0].attribution,'window-host-evidence-missing');assert.equal(applyRuntimeReports({records:[]},[row],{npm:candidate,browserEnv:make('browserEnv',base),chrome},expected).records.find(row=>row.engine==='npm').category,'runtime-unverified');}
 const candidate=make('npm',{...base,clock:'node-real',outputSuppressed:true,executedSourceSha256:observableExecutedSourceSha256(file),windowHost:observableEvidence(file)});assert.ok(compareBattery(candidate,chrome).subtests.every(row=>row.outcome==='window-host-needs-confirmation'));assert.equal(failureOracle(candidate,chrome).failures[0].attribution,'window-host-needs-confirmation');
 }
});

test('lost Observable delivery and synchronous fake timers fail host proofs',{skip:!enabled},()=>{
 const dir=mkdtempSync(join(tmpdir(),'observable-host-fault-')),preload=join(dir,'preload.mjs'),file=files[0];
 try{
  writeFileSync(preload,`import vm from 'node:vm';const old=vm.runInThisContext;vm.runInThisContext=function(code,options){if(options?.filename==='observable-listener-sentinel.js')code='EventTarget.prototype.when=function(){return new Observable(()=>{})};'+code;return Reflect.apply(old,this,[code,options])};`);
  let report=execute(file,resources(file),{NODE_OPTIONS:'--import='+pathToFileURL(preload).href});assert.equal(report.outcome,'unsupported');assert.match(report.reason,/Observable listener proof/);
  writeFileSync(preload,`globalThis.setTimeout=(fn,_delay,...args)=>{fn(...args);return 0};`);
  report=execute(file,resources(file),{NODE_OPTIONS:'--import='+pathToFileURL(preload).href});assert.equal(report.outcome,'unsupported');assert.match(report.reason,/real-task ordering proof/);
 }finally{rmSync(dir,{recursive:true,force:true})}
});

test('real subscriber callback assertion faults survive map and passive hosts',{skip:!enabled},()=>{
 const dir=mkdtempSync(join(tmpdir(),'observable-callback-fault-')),preload=join(dir,'preload.mjs');
 const cases=[
  ['dom/observable/tentative/observable-map.any.js',`Object.defineProperty(Subscriber.prototype,'active',{configurable:true,get(){return true}});`,'map(): Mapper errors are emitted to Observer error() handler'],
  ['dom/observable/tentative/observable-event-target.window.js',`{const old=EventTarget.prototype.when;EventTarget.prototype.when=function(type,options){return Reflect.apply(old,this,[type,options?.passive?{...options,passive:false}:options])}};`,''],
 ];
 try{
  for(const [file,mutation,name] of cases){writeFileSync(preload,`import vm from 'node:vm';const old=vm.runInThisContext;vm.runInThisContext=function(code,options){if(options?.filename===${JSON.stringify(file)})code=${JSON.stringify(mutation)}+code;return Reflect.apply(old,this,[code,options])};`);
   const report=execute(file,resources(file),{NODE_OPTIONS:'--import='+pathToFileURL(preload).href});assert.equal(report.complete.status,0);assert.equal(validObservableEvidence(report),true);assert.ok(report.results.some(row=>row.status===1&&(!name||row.name===name)),JSON.stringify(report));
  }
 }finally{rmSync(dir,{recursive:true,force:true})}
});


test('no-op reporter is rejected and corrupt ErrorEvents remain visible',
 {skip:!enabled||!process.env.OBSERVABLE_NO_REPORTER_ROOT},()=>{
 const file=files[0],old=execute(file,resources(file),{},root,process.env.OBSERVABLE_NO_REPORTER_ROOT);
 assert.equal(old.outcome,'unsupported');assert.match(old.reason,/global error reporting proof/);assert.deepEqual(old.results,[]);
 const dir=mkdtempSync(join(tmpdir(),'observable-error-event-fault-')),preload=join(dir,'preload.mjs');
 try {
  const module=pathToFileURL(join(integration,'src/runtime/error-reporting.mjs')).href;
  writeFileSync(preload,`import {ErrorEvent} from ${JSON.stringify(module)};Object.defineProperty(ErrorEvent.prototype,'error',{configurable:true,get(){return null}});`);
  const report=execute(file,resources(file),{NODE_OPTIONS:'--import='+pathToFileURL(preload).href});
  assert.equal(report.outcome,'unsupported');assert.match(report.reason,/global error reporting proof/);
  for(const name of ['observer','source','late'])assert.match(report.workerStderr,new RegExp('observable-'+name+'-sentinel'));
 }finally{rmSync(dir,{recursive:true,force:true})}
});

test('genuine unhandled source errors reach WPT harness status', {skip:!enabled},()=>{
 const dir=mkdtempSync(join(tmpdir(),'observable-unhandled-fault-')),preload=join(dir,'preload.mjs'),file=files[0];
 try {
  writeFileSync(preload,`import vm from 'node:vm';const old=vm.runInThisContext;vm.runInThisContext=function(code,options){if(options?.filename===${JSON.stringify(file)})code="new Observable(s=>s.next(1)).subscribe(()=>{throw Error('unhandled-observable-source-fault')});"+code;return Reflect.apply(old,this,[code,options])};`);
  const report=execute(file,resources(file),{NODE_OPTIONS:'--import='+pathToFileURL(preload).href});
  assert.notEqual(report.complete?.status,0);assert.match(report.complete?.message??'',/unhandled-observable-source-fault/);
 }finally{rmSync(dir,{recursive:true,force:true})}
});


test('aliased Error constructors cannot satisfy Node-main realm proof',{skip:!enabled},()=>{
 const dir=mkdtempSync(join(tmpdir(),'observable-error-alias-')),preload=join(dir,'preload.mjs'),file=files[0];
 try {
  for(const name of ['Error','TypeError','RangeError']) {
   writeFileSync(preload,`import vm from 'node:vm';globalThis[${JSON.stringify(name)}]=vm.runInNewContext(${JSON.stringify(name)});`);
   const report=execute(file,resources(file),{NODE_OPTIONS:'--import='+pathToFileURL(preload).href});
   assert.equal(report.outcome,'unsupported');assert.match(report.reason,/intrinsic error constructors/);assert.deepEqual(report.results,[]);
  }
 }finally{rmSync(dir,{recursive:true,force:true})}
});


test('post-completion unhandled Promise rejection cannot disappear on process exit',{skip:!enabled},()=>{
 const dir=mkdtempSync(join(tmpdir(),'observable-unhandled-rejection-')),preload=join(dir,'preload.mjs'),file=files[0];
 try {
  writeFileSync(preload,`import vm from 'node:vm';const old=vm.runInThisContext;vm.runInThisContext=function(code,options){if(options?.filename===${JSON.stringify(file)})code="Promise.reject(Error('unhandled-observable-promise-fault'));"+code;return Reflect.apply(old,this,[code,options])};`);
  const report=execute(file,resources(file),{NODE_OPTIONS:'--import='+pathToFileURL(preload).href});
  assert.equal(report.outcome,'harness-error');assert.match(report.reason,/Unhandled Node rejection/);assert.match(report.asyncErrors[0].message,/unhandled-observable-promise-fault/);assert.match(report.workerStderr,/unhandled-observable-promise-fault/);
 }finally{rmSync(dir,{recursive:true,force:true})}
});
