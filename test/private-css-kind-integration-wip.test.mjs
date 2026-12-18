import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';
import {createDefaultCssCapture} from '../src/runtime/css-default-capture.mjs';
import {loadNativeCss} from './opt-in-helpers/native.mjs';
const policy=JSON.parse(loadNativeCss().cssRuntimePolicyV1()).snapshot;
test('native CSS rejects cross-kind prototype relabeling on genuine wrappers',()=>{
 for(const kind of ['element','text','comment','pi','doctype','shadow']){
  const {document,window}=createEnvironment('<body><div></div><template>text</template></body>');let node;
  if(kind==='element')node=document.body.firstElementChild;
  else if(kind==='shadow')node=document.body.firstElementChild.attachShadow({mode:'open'});
  else if(kind==='doctype'){node=document.implementation.createDocumentType('html','','');document.insertBefore(node,document.firstChild);}
  else{node=kind==='text'?document.createTextNode('text'):kind==='comment'?document.createComment('text'):document.createProcessingInstruction('pi','text');document.body.append(node);}
  const capture=createDefaultCssCapture();capture.capture(document,policy);
  Object.setPrototypeOf(node,kind==='text'?window.Comment.prototype:window.Text.prototype);
  if(!Object.hasOwn(node,'_data'))Object.defineProperty(node,'_data',{value:'forged text',configurable:true});
  assert.throws(()=>capture.capture(document,policy),/node kind mismatch/,kind);
 }
});
test('private CSS kind reads reject Proxy wrappers without guest traps',async()=>{
 const {nativeCssNodeKind,Node}=await import('../src/runtime/dom.mjs');
 const {document}=createEnvironment(),element=document.createElement('div');let calls=0;
 const proxy=new Proxy(element,{get(){calls++;throw Error('guest');},getPrototypeOf(){calls++;throw Error('guest');}});
 assert.equal(nativeCssNodeKind(proxy),null);assert.equal(nativeCssNodeKind(new Node(document)),null);assert.equal(nativeCssNodeKind(document.createDocumentFragment()),'fragment');assert.equal(calls,0);
});
