import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {NEXT50_BLANK_FRAME_SOURCES as sources,NEXT50_BLANK_FRAME_HELPERS as helpers,isNext50BlankFrame,isNext50BlankFrameHelper,validNext50BlankFrameResources,validNext50BlankFrameHost} from './next50-blank-frames.mjs';
const file='dom/nodes/Node-isConnected.html';
const resources={[file]:sources[file],'resources/testharness.js':helpers['resources/testharness.js'],'resources/testharnessreport.js':helpers['resources/testharnessreport.js']};
test('isConnected resource closure excludes extra helpers and changed fixture bytes',()=>{
  assert.equal(validNext50BlankFrameResources(file,resources),true);
  assert.equal(validNext50BlankFrameResources(file,{...resources,'dom/nodes/attributes.js':helpers['dom/nodes/attributes.js']}),false);
  assert.equal(validNext50BlankFrameResources(file,{...resources,[file]:'0'.repeat(64)}),false);
});
test('isConnected host requires authentic four-level nested realm controls',()=>{
  const proof=Object.fromEntries(['independentWindow','independentDocument','independentNode','independentObject','independentTypeError','evalRealm','defaultView','frameElement','framesAlias','framesIndex','childConformance','retainedNode','retainedImplementation','detachedContentNull'].map(key=>[key,true]));proof.rootPiAccepted=false;
  const row={file,frameHost:{model:'vm-same-origin-blank-frame',proof,nested:{levels:4,distinctRealms:true,modeInherited:true,retainedConnected:true},loadOrder:{scheduled:3,childLoads:0,discarded:3,parentLoads:1,parentAfterChildren:true}}};
  assert.equal(validNext50BlankFrameHost('npm',row,'chrome-158'),true);
  for(const key of ['distinctRealms','modeInherited','retainedConnected'])assert.equal(validNext50BlankFrameHost('npm',{...row,frameHost:{...row.frameHost,nested:{...row.frameHost.nested,[key]:false}}},'chrome-158'),false);
  assert.equal(validNext50BlankFrameHost('npm',{...row,frameHost:{...row.frameHost,nested:undefined}},'chrome-158'),false);
});
test('isConnected admits only exact upstream source, URL and harness bytes',{skip:!process.env.WPT_ROOT},()=>{
  const read=name=>readFileSync(join(process.env.WPT_ROOT,name)),source=read(file);
  assert.equal(isNext50BlankFrame(file,'/'+file,source),true);
  assert.equal(isNext50BlankFrame(file,'/'+file+'?other',source),false);
  assert.equal(isNext50BlankFrame(file,'/'+file,Buffer.concat([source,Buffer.from(' ')])),false);
  assert.equal(isNext50BlankFrameHelper(file,'/'+file,source,'resources/testharness.js',read('resources/testharness.js')),true);
  assert.equal(isNext50BlankFrameHelper(file,'/'+file,source,'dom/nodes/attributes.js',read('dom/nodes/attributes.js')),false);
});
