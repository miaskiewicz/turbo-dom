import {loadNativeCss} from './opt-in-helpers/native.mjs';
// Internal capture admission contracts, separate from public Step4 acceptance.
import test from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment,Document,Node} from './opt-in-helpers/runtime.mjs';
import {nativeCssTextRealmPrototype} from '../src/runtime/dom.mjs';
import {createDefaultCssCapture,CssDomSnapshotLimitError,CssDomSnapshotCapabilityError,nativeCssConnected} from '../src/runtime/css-default-capture.mjs';
const policy=JSON.parse(loadNativeCss().cssRuntimePolicyV1()).snapshot;
function prototypeRefusal(prototype,reason){
 const expected=nativeCssTextRealmPrototype(prototype)?'unknown native prototype':reason;
 return error=>error instanceof CssDomSnapshotCapabilityError&&error.message==='turbo-dom: CSS DOM snapshot '+expected;
}
function environment(){return createEnvironment('<body><div id="x" title="é">hello<b>world</b></div>');}
function limited(action,name){assert.throws(action,error=>error instanceof CssDomSnapshotLimitError&&error.limit===name);}
test('real snapshot admits measured exact counts and refuses each one-short quota',()=>{
 const {document}=environment(),capture=createDefaultCssCapture(),wide=capture.capture(document,policy);
 const exact={...policy,...wide.used,maxDepth:Math.max(...wide.records.map(row=>row.physicalPath.length-1))};
 const admitted=capture.capture(document,exact);assert.equal(admitted.records.length,wide.records.length);
 for(const name of ['maxNodes','maxPathUnits','maxTextUnits','maxAttributes','maxAttributeUnits','maxDepth'])limited(()=>capture.capture(document,{...exact,[name]:exact[name]-1}),name);
 for(const name of ['maxNodes','maxPathUnits','maxTextUnits','maxAttributes','maxAttributeUnits','maxDepth'])limited(()=>capture.capture(document,{...policy,[name]:0}),name);
 assert.throws(()=>capture.capture(document,{...policy,maxNodes:-1}),TypeError);
});
test('empty genuine no-buffer Document admits zero text and attrs then resets world identity',()=>{
 const document=new Document(),capture=createDefaultCssCapture();assert.equal(document.__buf,null);
 assert.throws(()=>capture.capture(document,policy),/unknown __version/);
 const temporary=document.createComment('');document.appendChild(temporary);document.removeChild(temporary);
 const snapshot=capture.capture(document,{...policy,maxNodes:1,maxPathUnits:2,maxDepth:0,maxTextUnits:0,maxAttributes:0,maxAttributeUnits:0});assert.equal(snapshot.records.length,1);assert.equal(snapshot.records[0].kind,'document');
 capture.reset(document);const next=capture.capture(document,policy);assert.notEqual(next.world.identity,snapshot.world.identity);assert.throws(()=>snapshot.nodeId(new Document()),/outside snapshot/);
});
test('real template contents remain inert across materialization and buffer-cache recapture',()=>{
 const {document}=createEnvironment('<body><template><b title="inert">hidden</b></template><p>shown</p>');
 const template=document.querySelector('template');assert.equal(template.content.querySelector('b').textContent,'hidden');
 const body=document.body;const capture=createDefaultCssCapture();const snapshot=capture.capture(document,policy);
 assert.equal(snapshot.records.some(row=>row.tag==='b'),false);assert.equal(snapshot.records.some(row=>row.text==='hidden'),false);assert.equal(snapshot.records.some(row=>row.tag==='template'),true);
 const owner=document.__inert;assert.ok(owner instanceof Document);assert.notEqual(owner,document);
 const fresh=createEnvironment('<body><template><b>hidden</b></template></body>').document;
 Object.defineProperty(fresh,'__inert',{configurable:true,value:new Document()});assert.throws(()=>capture.capture(fresh,policy),/unknown __inert/);
 assert.equal(capture.capture(document,policy).records.some(row=>row.tag==='p'),true);
});
test('lazy template buffer validates both absent and materialized inert caches',()=>{
 const markup='<body><template><b>hidden</b></template><p>shown</p>', capture=createDefaultCssCapture();
 const fresh=createEnvironment(markup).document;
 assert.equal(fresh.__inert,undefined);
 assert.equal(capture.capture(fresh,policy).records.some(row=>row.tag==='template'),true);
 const other=createEnvironment(markup).document, buffer=other.__buf, html=buffer.firstChild(0);
 const body=buffer.nextSib(buffer.firstChild(html)), template=buffer.firstChild(body);
 const wrapper=other.__nodeAt(template);
 assert.equal(wrapper.localName,'template');assert.ok(other.__inert instanceof Document);
 const rows=capture.capture(other,policy).records;
 assert.equal(rows.some(row=>row.tag==='template'),true);assert.equal(rows.some(row=>row.tag==='b'),false);
});
test('real namespace creation is preserved while tampered namespace refuses',()=>{
 const {document}=createEnvironment('<body>');const element=document.createElementNS('urn:actual','test');document.body.append(element);const capture=createDefaultCssCapture();assert.equal(capture.capture(document,policy).records.find(row=>row.element===element).namespace,'urn:actual');
 element.__ns='unknown-native-namespace';assert.throws(()=>capture.capture(document,policy),/unknown namespace/);
});
test('owned cache accessors refuse without getter calls and native method failures preserve identity',()=>{
 const {document}=environment();let calls=0;
 assert.ok(Object.isFrozen(document.__cache));
 Object.defineProperty(document,'__cache',{configurable:true,get(){calls++;throw Error('cache getter');}});
 assert.throws(()=>createDefaultCssCapture().capture(document,policy),/unknown __cache/);assert.equal(calls,0);delete document.__cache;
 const error=new Error('limits original');const caps=new Proxy(policy,{get(target,key){if(key==='maxNodes')throw error;return Reflect.get(target,key);}});assert.throws(()=>createDefaultCssCapture().capture(document,caps),caught=>caught===error);
});
test('assigned-slot composed paths consume the same aggregate quota including shadow hosts',()=>{
 const {document}=createEnvironment('<body><div><b>x</b></div>'),host=document.querySelector('div');host.attachShadow({mode:'closed'}).innerHTML='<section><slot></slot></section>';
 const capture=createDefaultCssCapture(),wide=capture.capture(document,policy);const slotted=wide.records.find(row=>row.tag==='b');assert.ok(slotted.assignedSlotPath.length>0);
 assert.equal(capture.capture(document,{...policy,maxPathUnits:wide.used.maxPathUnits}).used.maxPathUnits,wide.used.maxPathUnits);
 limited(()=>capture.capture(document,{...policy,maxPathUnits:wide.used.maxPathUnits-1}),'maxPathUnits');
 limited(()=>capture.capture(document,{...policy,maxDepth:slotted.assignedSlotPath.length-2}),'maxDepth');
});
test('same-owner detached focus ancestry is depth-bounded and cycles refuse honestly',()=>{
 const {document}=createEnvironment('<body>');const root=document.createElement('div');let parent=root;
 for(let i=0;i<8;i++){const next=document.createElement('div');parent.appendChild(next);parent=next;}
 const input=document.createElement('input');parent.appendChild(input);input.focus();assert.notEqual(document.__active,input);document.__setActive(input);const capture=createDefaultCssCapture();
 limited(()=>capture.capture(document,{...policy,maxDepth:3}),'maxDepth');
 assert.equal(capture.capture(document,policy).records.some(row=>row.element===input),false);
 Object.defineProperty(input,'parentNode',{configurable:true,writable:true,value:input});assert.throws(()=>capture.capture(document,policy),/unknown parentNode/);
});
test('the same capture tracks a new document buffer after an environment reset',()=>{
 const env=environment(),capture=createDefaultCssCapture();
 const before=capture.capture(env.document,policy);
 env.reset('<body><p id="after">New document content</p></body>');
 const after=capture.capture(env.document,policy);
 assert.equal(after.world.identity,before.world.identity);
 assert.notEqual(after.world.incarnation,before.world.incarnation);
 assert.equal(after.records.some(row=>row.tag==='p'),true);
 assert.equal(after.records.some(row=>row.tag==='b'),false);
});
test('native element connectivity checks stay within the requested depth',()=>{
 const {document}=environment(),element=document.getElementById('x');
 limited(()=>nativeCssConnected(element,document,0),'maxDepth');
 assert.equal(nativeCssConnected(element,document,policy.maxDepth),true);
 const base=new Node(document);
 document.body.appendChild(base);
 assert.throws(()=>createDefaultCssCapture().capture(document,policy),/foreign node/);
});
test('native reads check element kind, ownership, and original parent edges',()=>{
 const {document,window}=environment(),element=document.getElementById('x');
 assert.throws(()=>window.getComputedStyle(document.createTextNode('text')),/requires an Element/);
 const other=environment().document;
 Object.defineProperty(element,'ownerDocument',{configurable:true,writable:true,value:null});
 assert.throws(()=>window.getComputedStyle(element),/unknown ownerDocument/);
 element.ownerDocument=other;
 assert.throws(()=>createDefaultCssCapture().capture(document,policy),/unknown ownerDocument/);
 delete element.ownerDocument;
 Object.defineProperty(element,'parentNode',{configurable:true,writable:true,value:element});
 assert.throws(()=>nativeCssConnected(element,document,policy.maxDepth),/unknown parentNode/);
 assert.throws(()=>createDefaultCssCapture().capture(document,policy),/unknown parentNode/);
 element.parentNode={};
 assert.throws(()=>nativeCssConnected(element,document,policy.maxDepth),/unknown parentNode/);
 delete element.parentNode;
 assert.equal(nativeCssConnected(element,document,policy.maxDepth),true);
});
test('native capture checks shadow host edges and does not cross foreign documents',()=>{
 const {document}=environment(),host=document.getElementById('x');
 const root=host.attachShadow({mode:'open'});
 const child=document.createElement('input');
 root.appendChild(child);
 assert.equal(nativeCssConnected(child,document,policy.maxDepth),true);
 assert.equal(nativeCssConnected(child,environment().document,policy.maxDepth),false);
 Object.defineProperty(root,'host',{value:document.body,configurable:true});
 assert.throws(()=>createDefaultCssCapture().capture(document,policy),/overridden host/);
 delete root.host;
 assert.equal(createDefaultCssCapture().capture(document,policy).roots.length,2);
});
test('native capture ignores public attribute copies and validates text values',()=>{
 const {document}=environment(),element=document.getElementById('x');
 const capture=createDefaultCssCapture();
 element.setAttribute('title','updated');
 const attrs=element.__attrs, attribute=attrs.find(row=>row.name==='title');
 const index=attrs.indexOf(attribute);
 attrs[index]={name:'title',value:'foreign'};
 assert.ok(capture.capture(document,policy).records.length); assert.equal(element.getAttribute('title'),'updated');
 attrs[index]=attribute;
 attribute.value=42;
 assert.ok(capture.capture(document,policy).records.length); assert.equal(element.getAttribute('title'),'updated');
 attribute.value='updated';
 const text=element.firstChild;
 text._data=null;
 assert.throws(()=>capture.capture(document,policy),/unknown text/);
 text._data='hello';
 assert.ok(capture.capture(document,policy).records.some(row=>row.kind==='text'));
});
test('capture detects unavailable native helpers and recovers after restoration',()=>{
 const {document}=environment(),capture=createDefaultCssCapture();
 const expectRefusal=(owner,key,change,message)=>{
   const original=Object.getOwnPropertyDescriptor(owner,key);
   let failure;
   try {
     change();
     capture.capture(document,policy);
   } catch (error) {
     failure=error;
   } finally {
     if(original)Object.defineProperty(owner,key,original);
     else delete owner[key];
   }
   assert.match(failure?.message ?? '',message);
 };
 expectRefusal(Array.prototype,Symbol.iterator,()=>{delete Array.prototype[Symbol.iterator]},/overridden array iterator/);
 expectRefusal(Map.prototype,'has',()=>{delete Map.prototype.has},/overridden collection helper/);
 expectRefusal(WeakMap.prototype,'delete',()=>{Object.defineProperty(WeakMap.prototype,'delete',{configurable:true,get(){return undefined}})},/overridden collection helper/);
 expectRefusal(Array,Symbol.species,()=>{Object.defineProperty(Array,Symbol.species,{value:Array,configurable:true})},/overridden array constructor\/species/);
 expectRefusal(String.prototype,'charCodeAt',()=>{delete String.prototype.charCodeAt},/overridden string helper/);
 // The browser-visible Document prototype is now local to its window.
 const localDocument=Object.getPrototypeOf(Object.getPrototypeOf(document));
 expectRefusal(localDocument,'__nodeAt',()=>{delete localDocument.__nodeAt},/unknown __version/);
 expectRefusal(Object.prototype,'7',()=>{Object.defineProperty(Object.prototype,'7',{value:undefined,writable:true,configurable:true})},/indexed prototype storage/);
 expectRefusal(Document.prototype,'__inert',()=>{Object.defineProperty(Document.prototype,'__inert',{value:undefined,writable:true,configurable:true})},/constructor field __inert/);
 assert.equal(capture.capture(document,policy).records.some(row=>row.tag==='b'),true);
});
test('selector state follows genuine control data and rejects unknown state descriptors',()=>{
 const {document,window}=createEnvironment('<body><style>input{color:blue}input:checked{color:red}</style><input type="checkbox">');
 const control=document.querySelector('input');
 // Defining internal fields (`__checked`, `nodeType`) directly is a raw poke that
 // advances neither the document version nor the render token, so under the warm
 // cache a repeat read would be served warm and skip the capture that refuses them.
 // A certified DOM edit (bump()) before each defensive read advances the token and
 // forces the cold capture, so every refusal is exercised on a genuine scan. It runs
 // on document.body so it never touches the control's poisoned fields.
 let warmBump=0;const bump=()=>document.body.setAttribute('data-warm',String(++warmBump));
 assert.equal(window.getComputedStyle(control).color,'rgb(0, 0, 255)');
 control.checked=true;
 assert.equal(window.getComputedStyle(control).color,'rgb(255, 0, 0)');
 let calls=0;
 Object.defineProperty(control,'__checked',{configurable:true,get(){calls++;return true}});
 bump();assert.throws(()=>window.getComputedStyle(control),/unknown native state __checked/);
 assert.equal(calls,0);
 Object.defineProperty(control,'__checked',{value:false,writable:true,configurable:true});
 bump();assert.equal(window.getComputedStyle(control).color,'rgb(255, 0, 0)');
 Object.defineProperty(control,'nodeType',{value:1,configurable:true});
 bump();assert.equal(window.getComputedStyle(control).color,'rgb(255, 0, 0)');
 Object.defineProperty(control,'nodeType',{value:3,configurable:true});
 bump();assert.throws(()=>window.getComputedStyle(control),/changed native nodeType/);
});
test('native capture treats stale buffered wrappers and invalid node data as unavailable',()=>{
 const {document}=environment(),buffer=document.__buf,capture=createDefaultCssCapture();
 const htmlIndex=buffer.firstChild(0),index=buffer.nextSib(buffer.firstChild(htmlIndex));
 const type=buffer.soa.nodeType[index], cache=document.__cache;
 assert.throws(()=>{cache[index]={};},TypeError);
 Object.defineProperty(document,'__cache',{configurable:true,value:{}});
 assert.throws(()=>capture.capture(document,policy),/unknown __cache/);
 delete document.__cache;
 buffer.soa.nodeType[index]=0;
 assert.throws(()=>capture.capture(document,policy),/unknown buffered node type/);
 buffer.soa.nodeType[index]=type;
 assert.ok(capture.capture(document,policy).records.some(row=>row.tag==='body'));
});
test('a connected focused element needs a genuine element wrapper and admitted state getter',()=>{
 const {document,window}=createEnvironment('<body><style>input:focus{color:red}</style><input>');
 const input=document.querySelector('input'),element=Object.getPrototypeOf(input);
 // Poking `document.__active` and the prototype `required` descriptor directly are
 // raw edits that leave the render token unchanged; a certified DOM edit (bump())
 // before each defensive read forces the cold capture so every refusal and the
 // recovery are exercised on a genuine scan. bump() runs on document.body so it
 // never touches the poisoned focus target or prototype.
 let warmBump=0;const bump=()=>document.body.setAttribute('data-warm',String(++warmBump));
 input.focus();
 assert.equal(window.getComputedStyle(input).color,'rgb(255, 0, 0)');
 document.__active=document.createTextNode('not an element');
 bump();assert.throws(()=>window.getComputedStyle(input),/foreign focused node/);
 document.__active=input;
 const original=Object.getOwnPropertyDescriptor(element,'required'),refuses=prototypeRefusal(element,'changed native required getter');let getterCalls=0;
 for(const fault of [{configurable:true,value:false},{configurable:true,get(){getterCalls++;throw Error('guest required');}}]){
  try {
   Object.defineProperty(element,'required',fault);
   bump();assert.throws(()=>window.getComputedStyle(input),refuses);assert.equal(getterCalls,0);
  } finally {Object.defineProperty(element,'required',original);}
  bump();assert.equal(window.getComputedStyle(input).color,'rgb(255, 0, 0)');
 }
});

test('native selector snapshots reject nonprimitive and inherited private state without coercion',()=>{
 const {document}=createEnvironment('<body><input>'),input=document.querySelector('input');
 const capture=createDefaultCssCapture();
 for(const name of ['__checked','__selected','__ce','__ceIs']){
  const own=Object.getOwnPropertyDescriptor(input,name);
  Object.defineProperty(input,name,{value:{},configurable:true,writable:true});
  assert.throws(()=>capture.capture(document,policy),/nonprimitive native state/);
  if(own)Object.defineProperty(input,name,own);else delete input[name];
 }
 const proto=Object.getPrototypeOf(input),old=Object.getOwnPropertyDescriptor(proto,'__selected'),refuses=prototypeRefusal(proto,'inherited native state');let getterCalls=0;
 delete input.__selected;
 for(const fault of [{value:false,configurable:true},{get(){getterCalls++;throw Error('guest selected');},configurable:true}]){
  try{
   Object.defineProperty(proto,'__selected',fault);
   assert.throws(()=>capture.capture(document,policy),refuses);assert.equal(getterCalls,0);
  }finally{if(old)Object.defineProperty(proto,'__selected',old);else delete proto.__selected;}
  assert.ok(capture.capture(document,policy));
 }
});
test('child snapshots cannot be changed and forged storage refuses capture',()=>{
 const {document}=environment(),body=document.body,children=body.childNodes;
 assert.ok(children.length);
 const capture=createDefaultCssCapture(),storage=body.__kids;
 assert.ok(Object.isFrozen(storage));
 assert.throws(()=>Object.setPrototypeOf(storage,null),TypeError);
 assert.throws(()=>storage.push(storage[0]),TypeError);
 Object.defineProperty(body,'__kids',{configurable:true,value:[{}]});
 assert.throws(()=>capture.capture(document,policy),/unknown __kids/);
 delete body.__kids;
 assert.ok(capture.capture(document,policy));
});
test('lazy inflation ignores an overridden document node lookup',()=>{
 const {document}=createEnvironment('<body><a></a><b></b>'),body=document.body;
 let calls=0;
 document.__nodeAt=()=>{calls++;throw Error('guest');};
 try { body.__children(); } finally { delete document.__nodeAt; }
 assert.equal(calls,0);assert.notEqual(body.childNodes[0],body.childNodes[1]);
 assert.ok(createDefaultCssCapture().capture(document,policy));
});
test('materialized element namespace, tag and native kind descriptors remain checked',()=>{
 const {document}=environment(),element=document.getElementById('x'),capture=createDefaultCssCapture();
 const ns=element.__ns,tag=element.localName;
 element.__ns=7;
 assert.throws(()=>capture.capture(document,policy),/unknown namespace/);
 element.__ns='ns:';
 assert.equal(capture.capture(document,policy).records.find(row=>row.element===element).namespace,null);
 element.__ns=ns;Object.defineProperty(element,'localName',{value:7,configurable:true});
 assert.throws(()=>capture.capture(document,policy),/overridden localName/);
 delete element.localName;
 let proto=Object.getPrototypeOf(element);while(!Object.hasOwn(proto,'nodeType'))proto=Object.getPrototypeOf(proto);const old=Object.getOwnPropertyDescriptor(proto,'nodeType'),refuses=error=>/unknown ownerDocument/.test(error.message);let getterCalls=0;
 for(const fault of [{value:1,configurable:true},{get(){getterCalls++;throw Error('guest nodeType');},configurable:true}]){
  try{
   Object.defineProperty(proto,'nodeType',fault);
   assert.throws(()=>capture.capture(document,policy),refuses);assert.equal(getterCalls,0);
  }finally{Object.defineProperty(proto,'nodeType',old);}
  assert.ok(capture.capture(document,policy));
 }
});
test('buffered sibling cycles and out-of-range columns refuse before materialization',()=>{
 for(const corrupt of ['cycle','missing','text']){
  const {document}=createEnvironment(`<body><div>${corrupt}</div>`),body=document.body,buf=document.__buf;
  const capture=createDefaultCssCapture(),index=body.__idx;
  if(corrupt==='cycle'){
   const first=buf.soa.firstChild[index],old=buf.soa.nextSib[first];buf.soa.nextSib[first]=first;
   try{assert.throws(()=>capture.capture(document,policy),/cyclic buffer children/);}finally{buf.soa.nextSib[first]=old;}
  }else if(corrupt==='missing'){
   const old=buf.soa.firstChild[index];buf.soa.firstChild[index]=-2;
   try{assert.throws(()=>capture.capture(document,policy),/unknown input cell/);}finally{buf.soa.firstChild[index]=old;}
  }else{
   const tag=buf.soa.tagId[buf.soa.firstChild[index]],old=buf.soa.tagNames[tag];buf.soa.tagNames[tag]=false;
   try{assert.throws(()=>capture.capture(document,policy),/invalid tagNames text/);}finally{buf.soa.tagNames[tag]=old;}
  }
 }
});

test('detached focus requires same-owner native ancestry and cannot forge connected membership',()=>{
 for(const kind of ['foreign-owner','foreign-parent','missing-member']){
  const {document}=createEnvironment(`<body><p>${kind}</p>`),input=document.createElement('input');
  document.__setActive(input);
  if(kind==='foreign-owner')Object.defineProperty(input,'ownerDocument',{configurable:true,value:createEnvironment('<p>other</p>').document});
  if(kind==='foreign-parent')Object.defineProperty(input,'parentNode',{configurable:true,value:{}});
  if(kind==='missing-member')Object.defineProperty(input,'parentNode',{configurable:true,value:document.body});
  const expected=kind==='foreign-owner'?/unknown ownerDocument/:/unknown parentNode/;
  assert.throws(()=>createDefaultCssCapture().capture(document,policy),expected);
 }
});

test('native capture refuses namespaced attribute rows',()=>{
 const {document}=environment(),element=document.getElementById('x'),capture=createDefaultCssCapture();
 capture.capture(document,policy);
 element.setAttributeNS('urn:test','class','a');
 assert.throws(()=>capture.capture(document,policy),/namespaced attribute/);
 element.removeAttributeNS('urn:test','class');
 assert.doesNotThrow(()=>capture.capture(document,policy));
});
