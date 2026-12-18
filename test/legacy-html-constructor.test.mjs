import{test}from'node:test';
import assert from'node:assert/strict';
import{readFileSync}from'node:fs';
import{createHash}from'node:crypto';
import{runInNewContext}from'node:vm';
import{createEnvironment}from'../src/runtime/index.mjs';
import{createDefaultCssCapture}from'../src/runtime/css-default-capture.mjs';
import{loadNativeCss}from'./opt-in-helpers/native.mjs';
const source=readFileSync(new URL('../scripts/legacy-element-constructor-probe.js',import.meta.url),'utf8'),probe=runInNewContext(source),control=JSON.parse(readFileSync(new URL('./fixtures/legacy-element-constructor-chrome158-v2.json',import.meta.url)));
for(const mode of ['chrome-158','spec']){
 test(`legacy HTMLConstructor exact profile contract in ${mode}`,()=>{
  assert.equal(createHash('sha256').update(source).digest('hex'),control.probeSha256);
  const a=createEnvironment(undefined,{domConformance:mode}),b=createEnvironment(undefined,{domConformance:mode}),reported=[];
  a.window.reportError=b.window.reportError=error=>reported.push(error.name);
  const expected=structuredClone(control.result);
  if(mode==='spec'){expected.foreign.created[3]=true;expected.foreign.parsed[3]=true;expected.shared.b[3]=true;expected.nestedResult[1]=true;expected.prototypeGets=0;expected.goodPrototypeGets=1;}
  assert.deepEqual(JSON.parse(JSON.stringify(probe(a.window,b.window))),expected);
  assert.deepEqual(reported,mode==='spec'?[]:['TypeError','TypeError','TypeError','TypeError']);
 });
 test(`typed HTML constructor uses private factory and clears active state after throw in ${mode}`,()=>{
  const a=createEnvironment(undefined,{domConformance:mode}),b=createEnvironment(undefined,{domConformance:'spec'}),errors=[];
  a.window.reportError=b.window.reportError=error=>errors.push(error.name);
  class Good extends a.window.HTMLFontElement{}a.window.customElements.define('private-font-factory',Good,{extends:'font'});
  let gets=0;Object.defineProperty(a.document,'__newHtmlElement',{configurable:true,get(){gets++;throw Error('guest factory')}});
  try{const node=new Good();assert.equal(node.localName,'font');assert.ok(node instanceof Good);assert.equal(gets,0);}finally{delete a.document.__newHtmlElement;}
  let throws=true;
  class ForeignThrows extends a.window.HTMLFontElement{constructor(){super();if(throws){throws=false;throw Error('controlled construction error');}}}
  b.window.customElements.define('foreign-throwing-font',ForeignThrows,{extends:'font'});
  const failed=b.document.createElement('font',{is:'foreign-throwing-font'});assert.equal(failed.ownerDocument,b.document);assert.deepEqual(errors,['Error']);
  assert.throws(()=>new ForeignThrows(),TypeError);
  const recovered=b.document.createElement('font',{is:'foreign-throwing-font'});assert.ok(recovered instanceof ForeignThrows);assert.equal(recovered.ownerDocument,b.document);
 });
 test(`active construction owner chooses mode across realms from ${mode}`,()=>{
  const otherMode=mode==='spec'?'chrome-158':'spec',a=createEnvironment(undefined,{domConformance:mode}),b=createEnvironment(undefined,{domConformance:otherMode}),errors=[];
  a.window.reportError=b.window.reportError=error=>errors.push(error.name);
  class Foreign extends a.window.HTMLFontElement{}b.window.customElements.define('mixed-profile-font',Foreign,{extends:'font'});
  const node=b.document.createElement('font',{is:'mixed-profile-font'});assert.equal(node instanceof Foreign,otherMode==='spec');assert.equal(node.ownerDocument,b.document);
  assert.deepEqual(errors,otherMode==='spec'?[]:['TypeError']);assert.throws(()=>new Foreign(),TypeError);
 });
}

test('genuine derived legacy interfaces preserve bounded CSS provenance',()=>{
 const {document,window}=createEnvironment(),capture=createDefaultCssCapture(),policy=JSON.parse(loadNativeCss().cssRuntimePolicyV1()).snapshot;
 class Good extends window.HTMLFontElement{}window.customElements.define('css-derived-font',Good,{extends:'font'});document.body.append(new Good());assert.doesNotThrow(()=>capture.capture(document,policy));
 let traps=0;const proxy=new Proxy({},{getPrototypeOf(){traps++;throw Error('prototype trap')}});
 class Unknown extends window.HTMLFontElement{}Object.setPrototypeOf(Unknown.prototype,proxy);window.customElements.define('css-proxy-derived-font',Unknown,{extends:'font'});document.body.append(new Unknown());assert.equal(traps,0);assert.throws(()=>capture.capture(document,policy),/unknown native prototype/);assert.equal(traps,0);
});
