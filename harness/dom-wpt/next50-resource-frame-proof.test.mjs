import test from 'node:test';
import assert from 'node:assert/strict';
import {validNext50ResourceFrameHost} from './next50-resource-frame-proof.mjs';
import {NEXT50_FRAME_METADATA} from './next50-frame-metadata.mjs';
const file='dom/nodes/Node-parentNode.html',path='/dom/nodes/Node-parentNode-iframe.html';
// Schema mock only; real execution evidence is kept outside the suite.
function receipt(engine,mode){
 const proof=Object.fromEntries(['independentWindow','independentDocument','independentNode','independentObject','independentTypeError','evalRealm','defaultView','frameElement','framesAlias','framesIndex','childConformance','retainedNode','retainedImplementation','detachedContentNull'].map(key=>[key,true]));
 proof.rootPiAccepted=mode==='spec';
 return {file,frameHost:{model:engine==='npm'?'vm-same-origin-resource-frame':'native-same-origin-resource-frame',proof,loadOrder:{scheduled:2,childLoads:1,discarded:1,parentLoads:1,parentAfterChildren:true},rootDocument:{mimeType:'text/html',documentURL:'http://wpt.invalid/'+file,namespace:'http://www.w3.org/1999/xhtml',constructorName:'HTMLDocument',compatMode:'CSS1Compat'},responses:[{...structuredClone(NEXT50_FRAME_METADATA[path]),url:'http://wpt.invalid'+path,documentURL:'http://wpt.invalid'+path,conformanceAccepted:mode==='spec'}]}};
}
test('resource frame proof binds actual realm, URL, MIME, mode and parser metadata',()=>{
 for(const engine of ['npm','browserEnv'])for(const mode of ['chrome-158','spec']){
  assert.equal(validNext50ResourceFrameHost(engine,receipt(engine,mode),mode),true);
  for(const mutate of [
   row=>row.frameHost.proof.independentNode=false,
   row=>row.frameHost.loadOrder.parentAfterChildren=false,
   row=>row.frameHost.loadOrder.parentLoads=2,
   row=>row.frameHost.loadOrder.childLoads=0,
   row=>row.frameHost.proof.rootPiAccepted=!row.frameHost.proof.rootPiAccepted,
   row=>row.frameHost.rootDocument.mimeType='application/xml',
   row=>row.frameHost.rootDocument.constructorName='Document',
   row=>row.frameHost.rootDocument.documentURL+='changed',
   row=>row.frameHost.responses=[],
   row=>row.frameHost.responses.push(row.frameHost.responses[0]),
   row=>row.frameHost.responses[0].sha256='0'.repeat(64),
   row=>row.frameHost.responses[0].mimeType='application/xml',
   row=>row.frameHost.responses[0].compatMode='CSS1Compat',
   row=>row.frameHost.responses[0].doctype={name:'html',publicId:'',systemId:''},
   row=>row.frameHost.responses[0].documentURL+='changed',
   row=>row.frameHost.responses[0].conformanceAccepted=!row.frameHost.responses[0].conformanceAccepted,
  ]){const row=receipt(engine,mode);mutate(row);assert.equal(validNext50ResourceFrameHost(engine,row,mode),false);}
 }
});
