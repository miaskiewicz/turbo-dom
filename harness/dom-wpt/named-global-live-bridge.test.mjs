import {test} from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import {createEnvironment} from '../../src/runtime/index.mjs';
import {eventWindowOwnsDocument} from '../../src/runtime/events.mjs';
import {stageNamedGlobals,NAMED_WINDOW_IDS,NAMED_WINDOW_PROVIDER,NAMED_SELECTOR_SOURCES,EVENT_WINDOW_BLOBS,validWindowHost} from './cohorts/npm-window-events.mjs';

const move='dom/nodes/moveBefore/moveBefore-dir.html';
const fixture='<body><div id=dest></div><div id=target><span id=inner></span></div></body>';
for(const mode of ['chrome-158','spec'])test(`named VM bridge follows the runtime Window in ${mode}`,()=>{
  const env=createEnvironment(fixture,{domConformance:mode}),w=env.window,d=env.document;
  try{
    const context=vm.createContext({window:w,document:d});
    assert.equal(eventWindowOwnsDocument(w,d),true);
    assert.deepEqual(stageNamedGlobals(move,context,w,d),NAMED_WINDOW_IDS[move]);
    const target=d.getElementById('target'),inner=d.getElementById('inner');
    assert.equal(vm.runInContext('target===window.target && inner===window.inner',context),true);
    assert.equal(Object.hasOwn(w,'target'),false);
    assert.equal(Object.hasOwn(Object.getOwnPropertyDescriptor(context,'target'),'value'),false);
    target.id='renamed';assert.equal(vm.runInContext('target',context),undefined);assert.equal(context.inner,inner);
    target.remove();assert.equal(context.inner,undefined);
    target.id='target';d.body.append(target);assert.equal(context.target,target);
    const duplicate=d.body.appendChild(d.createElement('div'));duplicate.id='target';
    const collection=w.target;assert.equal(context.target,collection);assert.equal(collection.length,2);
    target.remove();assert.equal(context.target,duplicate);assert.equal(collection.length,1);
    duplicate.remove();assert.equal(context.target,undefined);assert.equal(collection.length,0);
    d.body.append(target);
    context.marker={own:true};vm.runInContext('target=marker',context);
    assert.equal(w.target,context.marker);assert.equal(Object.hasOwn(w,'target'),true);
    delete w.target;assert.equal(context.target,target);assert.equal(Object.hasOwn(w,'target'),false);
    assert.equal(vm.runInContext('target===document.getElementById("target")',context),true);
  }finally{env.reset();}
});

test('named bridge rejects real collisions and forged Window/document pairs',()=>{
  const env=createEnvironment(fixture),w=env.window,d=env.document,target=d.getElementById('target');
  try{
    assert.throws(()=>stageNamedGlobals(move,vm.createContext({target}),w,d),/cannot be staged/);
    Object.defineProperty(w,'target',{value:target,configurable:true});
    assert.throws(()=>stageNamedGlobals(move,vm.createContext({}),w,d),/cannot be staged/);delete w.target;
    const prototype=Object.getPrototypeOf(w);
    Object.defineProperty(prototype,'target',{value:target,configurable:true});
    try{assert.throws(()=>stageNamedGlobals(move,vm.createContext({}),w,d),/cannot be staged/);}finally{delete prototype.target;}
    const duplicate=d.body.appendChild(d.createElement('div'));duplicate.id='target';
    assert.throws(()=>stageNamedGlobals(move,vm.createContext({}),w,d),/cannot be staged/);duplicate.remove();
    let traps=0;const proxy=new Proxy(w,{get(){traps++;throw Error('fake read');}});
    assert.throws(()=>stageNamedGlobals(move,vm.createContext({}),proxy,d),/invalid runtime Window\/document pair/);assert.equal(traps,0);
    const fake={};const fakeDocument={defaultView:fake,querySelectorAll:()=>[target]};fake.document=fakeDocument;fake.target=target;
    assert.throws(()=>stageNamedGlobals(move,vm.createContext({}),fake,fakeDocument),/invalid runtime Window\/document pair/);
    const wrong=new w.Document(),ownDocument=Object.getOwnPropertyDescriptor(w,'document');wrong.defaultView=w;
    Object.defineProperty(w,'document',{...ownDocument,value:wrong});
    try{assert.equal(eventWindowOwnsDocument(w,wrong),false);assert.throws(()=>stageNamedGlobals(move,vm.createContext({}),w,wrong),/invalid runtime Window\/document pair/);}
    finally{Object.defineProperty(w,'document',ownDocument);}
    assert.equal(stageNamedGlobals('dom/nodes/moveBefore/nonce.html',{},fake,fakeDocument),undefined);
  }finally{env.reset();}
});

const root=process.env.WPT_TEST_ROOT;
const worker=fileURLToPath(new URL('./npm-window-event-worker.mjs',import.meta.url));
test('all four old401 named fixtures keep their original tests in both profiles',{skip:!root},()=>{
  for(const mode of ['chrome-158','spec']){
    let count=0;
    for(const file of Object.keys(NAMED_WINDOW_IDS)){
      const closure={[file]:EVENT_WINDOW_BLOBS[file],'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa','resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae'};
      const run=spawnSync(process.execPath,[worker,root,file,JSON.stringify(closure)],{encoding:'utf8',timeout:15000,env:{...process.env,TURBO_DOM_WPT_CONFORMANCE:mode}});
      assert.equal(run.status,0,run.stderr||run.stdout);const report=JSON.parse(run.stdout);
      assert.equal(report.complete?.status,0,report.reason);assert.ok(report.results.length);assert.ok(report.results.every(row=>row.status===0),JSON.stringify(report.results));
      assert.deepEqual(report.windowHost.namedGlobals,NAMED_WINDOW_IDS[file]);assert.equal(report.windowHost.namedProvider,NAMED_WINDOW_PROVIDER);assert.equal(validWindowHost('npm',report),true);
      if(NAMED_SELECTOR_SOURCES[file])assert.deepEqual(report.results.map(row=>row.name),NAMED_SELECTOR_SOURCES[file].names);else assert.equal(report.results.length,1);
      count+=report.results.length;
    }
    assert.equal(count,5);
  }
});
