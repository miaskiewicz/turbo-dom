import assert from 'node:assert/strict';
import test from 'node:test';
import { Document, Node, readNativeCssParent } from '../src/runtime/dom.mjs';

test('parent storage follows insertion, removal, fragments and adoption', () => {
  const one = new Document(), two = new Document(), root = one.createElement('root');
  one.append(root);
  const fragment = one.createDocumentFragment(), child = one.createElement('child');
  fragment.append(child); assert.equal(child.parentNode, fragment);
  root.append(fragment); assert.equal(child.parentNode, root); assert.equal(fragment.firstChild, null);
  two.adoptNode(child); assert.equal(child.parentNode, null); assert.equal(child.ownerDocument, two);
  assert.equal(root.firstChild, null); two.append(child); assert.equal(child.parentNode, two);
  two.removeChild(child); assert.equal(child.parentNode, null);
  assert.equal(Object.hasOwn(child, 'parentNode'), false);
  assert.equal(typeof Object.getOwnPropertyDescriptor(Node.prototype, 'parentNode').get, 'function');
});

test('private parent ignores overridden instance getters and setters', () => {
  const doc = new Document(), root = doc.createElement('root'), child = doc.createElement('child');
  doc.append(root); root.append(child); let calls = 0;
  Object.defineProperty(child, 'parentNode', {configurable:true, get(){calls++; throw Error('guest');}, set(){calls++; throw Error('guest');}});
  assert.equal(doc.contains(child), true);
  assert.throws(() => readNativeCssParent(child), /Overridden parentNode/);
  assert.equal(calls, 0);
});

test('private owner survives adoption and rejects public overrides for CSS', async () => {
  const {readNativeCssOwner} = await import('../src/runtime/dom.mjs');
  const first = new Document(), second = new Document(), node = first.createElement('x');
  first.append(node); assert.equal(readNativeCssOwner(node), first);
  second.adoptNode(node); assert.equal(readNativeCssOwner(node), second);
  let calls = 0;
  Object.defineProperty(node, 'ownerDocument', {configurable:true, get(){calls++; throw Error('guest');}});
  assert.throws(() => readNativeCssOwner(node), /Overridden ownerDocument/);
  assert.equal(calls, 0);
  delete node.ownerDocument; assert.equal(node.ownerDocument, second);
});

test('CSS tree readers reject modified native accessors without guest calls', async () => {
  const {readNativeCssParent, readNativeCssOwner} = await import('../src/runtime/dom.mjs');
  const doc = new Document(), element = doc.createElement('x');
  let calls = 0;
  assert.throws(() => readNativeCssParent({}), /Invalid native node/);
  assert.throws(() => readNativeCssOwner({}), /Invalid native node/);
  for (const [key, read] of [['parentNode',readNativeCssParent], ['ownerDocument',readNativeCssOwner]]) {
    const descriptor = Object.getOwnPropertyDescriptor(Node.prototype, key);
    try {
      Object.defineProperty(Node.prototype, key, {configurable:true, get(){calls++; throw Error('guest');}});
      assert.throws(() => read(element), new RegExp(`Overridden ${key}`));
      assert.equal(calls, 0);
    } finally { Object.defineProperty(Node.prototype, key, descriptor); }
  }
});

test('private snapshots cover native node types and reject broken ancestry', async () => {
  const {readNativeCssOwner} = await import('../src/runtime/dom.mjs');
  const doc = new Document(), xml = doc.implementation.createDocument(null, 'root');
  const nodes = [doc, xml, doc.createElement('x'), doc.createElementNS('http://www.w3.org/2000/svg','svg'),
    doc.createTextNode('x'), doc.createComment('x'), xml.createCDATASection('x'),
    xml.createProcessingInstruction('x','y'), doc.createDocumentFragment(),
    doc.implementation.createDocumentType('html','',''), doc.createElement('host').attachShadow({mode:'open'})];
  for (const node of nodes) { assert.equal(readNativeCssParent(node), null); assert.equal(readNativeCssOwner(node), node.nodeType === 9 ? node : node.ownerDocument); }
  const detached=doc.createElement('detached'); Object.setPrototypeOf(detached, null);
  assert.throws(()=>readNativeCssParent(detached), /Invalid node prototype/);
  assert.throws(()=>readNativeCssOwner(detached), /Invalid node prototype/);
});

test('child snapshots are immutable and refresh after every tree change', () => {
  const doc = new Document(), parent = doc.createElement('p'), a = doc.createElement('a'), b = doc.createElement('b');
  doc.append(parent); parent.append(a);
  const first = Node.prototype.__children.call(parent);
  assert.ok(Object.isFrozen(first)); assert.deepEqual(first, [a]);
  assert.throws(() => first.push(b), TypeError); assert.deepEqual([...parent.childNodes], [a]);
  parent.append(b); const second = parent.__kids;
  assert.notEqual(second, first); assert.deepEqual(first, [a]); assert.deepEqual(second, [a,b]);
  parent.removeChild(a); assert.deepEqual(parent.__kids, [b]);
  parent.textContent = ''; assert.deepEqual(parent.__kids, []);
});

test('NodeList callbacks cannot mutate the private child array', () => {
  const doc = new Document(), root = doc.createElement('root'), child = doc.createElement('child');
  doc.append(root); root.append(child); let leaked;
  root.childNodes.forEach((_node, _index, list) => { leaked = list; });
  assert.equal(leaked, root.childNodes); assert.equal(leaked.pop, undefined);
  assert.equal(root.firstChild, child); assert.equal(child.parentNode, root);
});

test('tree mutation does not expose private arrays to overridden Array methods', () => {
  const doc = new Document(), root = doc.createElement('root'), a = doc.createElement('a'), b = doc.createElement('b');
  doc.append(root); root.append(a);
  const oldIndex = Array.prototype.indexOf, oldSplice = Array.prototype.splice, seen = [];
  try {
    Array.prototype.indexOf = function (...args) { seen[seen.length] = this; return Reflect.apply(oldIndex, this, args); };
    Array.prototype.splice = function (...args) { seen[seen.length] = this; return Reflect.apply(oldSplice, this, args); };
    root.insertBefore(b, a); root.removeChild(a);
  } finally { Array.prototype.indexOf = oldIndex; Array.prototype.splice = oldSplice; }
  for (let i=0; i<seen.length; i++) assert.notEqual(Object.getPrototypeOf(seen[i]), null);
  assert.deepEqual([...root.childNodes], [b]);
});


test('NodeList forEach uses the live list with the initial length, like Chrome 158', () => {
  for (const mode of ['remove','append','removefirst']) {
    const doc = new Document(), root = doc.createElement('root');
    root.append(doc.createElement('a'),doc.createElement('b'),doc.createElement('i'));
    const list = root.childNodes, seen = [];
    list.forEach((value,index,receiver) => {
      seen.push([value.localName,index,receiver===list]);
      if (index===0) {
        if (mode==='remove') root.lastChild.remove();
        if (mode==='append') root.append(doc.createElement('u'));
        if (mode==='removefirst') root.firstChild.remove();
      }
    });
    const expected = mode==='remove' ? ['a','b'] : mode==='append' ? ['a','b','i'] : ['a','i'];
    assert.deepEqual(seen.map(row=>row[0]),expected);
    assert.ok(seen.every(row=>row[2]));
  }
});

test('NodeList iterators see later additions and stay done after exhaustion', () => {
  const doc = new Document(), root = doc.createElement('root');
  root.append(doc.createElement('a'));
  const list=root.childNodes, values=list.values(), entries=list.entries(), keys=list.keys();
  assert.equal(Object.prototype.toString.call(values),'[object Array Iterator]');
  assert.equal(values.next().value.localName,'a'); assert.deepEqual(entries.next().value,[0,root.firstChild]); assert.equal(keys.next().value,0);
  root.append(doc.createElement('b')); assert.equal(values.next().value.localName,'b'); assert.equal(entries.next().value[0],1); assert.equal(keys.next().value,1);
  assert.equal(values.next().done,true); root.append(doc.createElement('c')); assert.equal(values.next().done,true);
});

test('lazy inflation bypasses overridden Buffer methods and document lookup', async () => {
  const {createEnvironment} = await import('../src/runtime/index.mjs');
  const {document} = createEnvironment('<body><a></a><b></b>'), body = document.body, buffer = document.__buf;
  let calls = 0;
  for (const key of ['firstChild','nextSib','nodeType','tagName','ns'])
    Object.defineProperty(buffer,key,{configurable:true,get(){calls++;throw Error('guest');}});
  Object.defineProperty(document,'__nodeAt',{configurable:true,get(){calls++;throw Error('guest');}});
  assert.deepEqual(body.__children().map(node=>node.localName),['a','b']);
  assert.equal(calls,0);
});

test('lazy template inflation bypasses overridden template lookup', async () => {
  const {createEnvironment} = await import('../src/runtime/index.mjs');
  const {document} = createEnvironment('<body><template><b>text</b></template></body>'), body = document.body;
  let calls = 0;
  Object.defineProperty(document,'__templateDocument',{configurable:true,get(){calls++;throw Error('guest');}});
  const template = body.__children()[0];
  assert.equal(template.localName,'template'); assert.equal(calls,0);
  assert.equal(template.content.firstChild.localName,'b'); assert.equal(calls,0);
});

test('lazy inflation does not read an overridden Buffer soa getter', async () => {
  const {createEnvironment} = await import('../src/runtime/index.mjs');
  const {document} = createEnvironment('<body><a></a><b></b>'), body = document.body, buffer = document.__buf;
  let calls = 0;
  Object.defineProperty(buffer,'soa',{configurable:true,get(){calls++;throw Error('guest');}});
  assert.deepEqual(body.__children().map(node=>node.localName),['a','b']);
  assert.equal(calls,0);
});

test('lazy inflation does not read overridden parser column properties', async () => {
  const {createEnvironment} = await import('../src/runtime/index.mjs');
  const {document} = createEnvironment('<body><a></a><b></b>'), body = document.body, soa = document.__buf.soa;
  let calls = 0;
  const keys=['firstChild','nextSib','nodeType','tagId','tagNames','ns'], descriptors=keys.map(key=>Object.getOwnPropertyDescriptor(soa,key));
  try {
    for (const key of keys) Object.defineProperty(soa,key,{configurable:true,get(){calls++;throw Error('guest');}});
    assert.deepEqual(body.__children().map(node=>node.localName),['a','b']);
    assert.equal(calls,0);
  } finally { for(let i=0;i<keys.length;i++) Object.defineProperty(soa,keys[i],descriptors[i]); }
});

test('lazy inflation ignores parser table accessors added after parse', async () => {
  const {createEnvironment} = await import('../src/runtime/index.mjs');
  const {document} = createEnvironment('<body><a></a><b></b>'), body = document.body, soa = document.__buf.soa;
  const child = soa.firstChild[body.__idx], nameIndex = soa.tagId[child]; let calls = 0;
  const original=Object.getOwnPropertyDescriptor(soa.tagNames,String(nameIndex));
  try {
    Object.defineProperty(soa.tagNames,String(nameIndex),{configurable:true,get(){calls++;throw Error('guest');}});
    assert.deepEqual(body.__children().map(node=>node.localName),['a','b']);
    assert.equal(calls,0);
  } finally { Object.defineProperty(soa.tagNames,String(nameIndex),original); }
});

test('private parser tables reject accessor and non-string cells without invoking them', async () => {
  const {Buffer} = await import('../src/runtime/buffer.mjs');
  const input = {nodeType:new Uint8Array(1),ns:new Uint8Array(1),tagId:new Uint32Array(1),tagNames:['x'],
    firstChild:new Int32Array(1),nextSib:new Int32Array(1),textId:new Int32Array(1),strings:['x'],pubId:new Int32Array(1),sysId:new Int32Array(1),
    attrStart:new Int32Array(1),attrCount:new Uint16Array(1),attrNameId:new Uint32Array(0),attrNames:[],attrValueId:new Uint32Array(0),attrValues:[],attrPrefixId:new Uint32Array(0),attrPrefixes:[]};
  let calls=0;
  Object.defineProperty(input.tagNames,'0',{configurable:true,get(){calls++;throw Error('guest');}});
  assert.throws(()=>new Buffer(input).tagName(0),/Invalid parser table cell/);assert.equal(calls,0);
  Object.defineProperty(input.tagNames,'0',{configurable:true,value:{}});
  assert.throws(()=>new Buffer(input).tagName(0),/Invalid parser table cell/);
  input.tagNames=null;assert.throws(()=>new Buffer(input).tagName(0),/Invalid parser table/);
});

test('private document fields reject own and prototype overrides', async () => {
  const {readNativeCssCache,readNativeCssDocumentBuffer,readNativeCssInert} = await import('../src/runtime/dom.mjs');
  const doc=new Document();let calls=0;
  for(const [key,read] of [['__cache',readNativeCssCache],['__buf',readNativeCssDocumentBuffer],['__inert',readNativeCssInert]]) {
    assert.throws(()=>read({}),/Invalid native document/);
    Object.defineProperty(doc,key,{configurable:true,get(){calls++;throw Error('guest');}});
    assert.throws(()=>read(doc),new RegExp(`Overridden ${key}`));delete doc[key];
    const descriptor=Object.getOwnPropertyDescriptor(Document.prototype,key);
    try {
      Object.defineProperty(Document.prototype,key,{configurable:true,get(){calls++;throw Error('guest');}});
      assert.throws(()=>read(doc),new RegExp(`Overridden ${key}`));
    } finally { Object.defineProperty(Document.prototype,key,descriptor); }
  }
  assert.equal(calls,0);
});

test('cyclic or out-of-range parser child chains fail before publication', async () => {
  const {createEnvironment} = await import('../src/runtime/index.mjs');
  for(const mode of ['cycle','out-of-range']) {
    const sourceDoc=createEnvironment(`<body><a data-mode="${mode}"></a><b></b>`).document, soa=sourceDoc.__buf.soa;
    const html=soa.firstChild[0], bodyIndex=soa.nextSib[soa.firstChild[html]], index=soa.firstChild[bodyIndex], before=soa.nextSib[index];
    const document=new Document();
    try { soa.nextSib[index]=mode==='cycle' ? index : soa.nodeType.length+1; document.__load(soa); }
    finally { soa.nextSib[index]=before; }
    const body=document.body, child=document.__nodeAt(index);assert.equal(child.parentNode,null);
    assert.throws(()=>body.__children(),/Invalid parser child chain/);
    assert.equal(body.__kids,null);assert.equal(child.parentNode,null);
    assert.equal(sourceDoc.body.__children().length,2);
  }
});

test('invalid later parser metadata cannot publish earlier child parents', async () => {
  const {createEnvironment}=await import('../src/runtime/index.mjs');
  const sourceDoc=createEnvironment('<body><a></a><b></b>').document, soa=sourceDoc.__buf.soa;
  const html=soa.firstChild[0], bodyIndex=soa.nextSib[soa.firstChild[html]], first=soa.firstChild[bodyIndex], second=soa.nextSib[first], original=soa.tagId[second];
  const document=new Document();try {soa.tagId[second]=soa.tagNames.length+1;document.__load(soa);} finally {soa.tagId[second]=original;}
  const body=document.body,wrapper=document.__nodeAt(first);assert.equal(wrapper.parentNode,null);
  assert.throws(()=>body.__children(),/Invalid parser tag/);assert.equal(wrapper.parentNode,null);
  assert.equal(sourceDoc.body.__children().length,2);
});

test('private parser columns accept dense arrays and reject malformed input', async () => {
  const {Buffer}=await import('../src/runtime/buffer.mjs');
  const input={nodeType:[1],ns:[0],tagId:[0],tagNames:['x'],firstChild:[-1],nextSib:[-1],textId:[-1],strings:[],pubId:[-1],sysId:[-1],attrStart:[-1],attrCount:[0],attrNameId:[],attrNames:[],attrValueId:[],attrValues:[],attrPrefixId:[],attrPrefixes:[]};
  const buffer=new Buffer(input);input.firstChild[0]=0;assert.equal(buffer.firstChild(0),-1);
  input.firstChild={};assert.equal(new Buffer(input).firstChild(0),undefined);
  input.firstChild=[];assert.equal(new Buffer(input).firstChild(0),undefined);
  input.firstChild=[0];Object.defineProperty(input.firstChild,'0',{configurable:true,get(){throw Error('guest');}});
  assert.equal(typeof new Buffer(input).firstChild(0),'symbol');
  input.firstChild=[-1];input.nodeType=new DataView(new ArrayBuffer(1));
  assert.throws(()=>new Buffer(input),/Invalid parser column length/);
});

test('invalid parser node types and text do not publish earlier children', async () => {
  const {createEnvironment}=await import('../src/runtime/index.mjs');
  for(const mode of ['type','text']) {
    const sourceDoc=createEnvironment(`<body><a></a><b data-case="${mode}"></b></body>`).document,soa=sourceDoc.__buf.soa;
    const html=soa.firstChild[0],bodyIndex=soa.nextSib[soa.firstChild[html]],first=soa.firstChild[bodyIndex],second=soa.nextSib[first];
    const originalType=soa.nodeType[second],originalText=soa.textId[second],document=new Document();
    try {
      if(mode==='type')soa.nodeType[second]=255;else {soa.nodeType[second]=3;soa.textId[second]=soa.strings.length+1;}
      document.__load(soa);
    } finally {soa.nodeType[second]=originalType;soa.textId[second]=originalText;}
    const body=document.body,wrapper=document.__nodeAt(first);assert.equal(wrapper.parentNode,null);
    assert.throws(()=>body.__children(),/Invalid parser (node type|text)/);assert.equal(wrapper.parentNode,null);
    assert.equal(sourceDoc.body.__children().length,2);
  }
});

test('private tree columns ignore later public typed-array writes', async () => {
  const {createEnvironment}=await import('../src/runtime/index.mjs');
  const {document}=createEnvironment('<body><a></a><b></b>'),body=document.body,soa=document.__buf.soa;
  const index=body.__idx,before=soa.firstChild[index];
  try {soa.firstChild[index]=-1;assert.deepEqual(body.__children().map(node=>node.localName),['a','b']);}
  finally {soa.firstChild[index]=before;}
});

test('live Range and NodeIterator updates ignore overridden parent getters', () => {
  const doc=new Document(),root=doc.createElement('root'),branch=doc.createElement('branch'),text=doc.createTextNode('x'),tail=doc.createElement('tail');
  doc.append(root);root.append(branch,tail);branch.append(text);
  const range=doc.createRange();range.setStart(text,0);range.setEnd(text,1);
  const iterator=doc.createNodeIterator(root);assert.equal(iterator.nextNode(),root);assert.equal(iterator.nextNode(),branch);assert.equal(iterator.nextNode(),text);
  let calls=0;Object.defineProperty(text,'parentNode',{configurable:true,get(){calls++;throw Error('guest');}});
  Object.defineProperty(branch,'parentNode',{configurable:true,get(){calls++;throw Error('guest');}});
  root.removeChild(branch);
  assert.equal(range.startContainer,root);assert.equal(range.startOffset,0);
  assert.equal(iterator.nextNode(),tail);assert.equal(calls,0);
});

test('MutationObserver delivery ignores overridden internal methods and parent getters', async () => {
  const {MutationObserver}=await import('../src/runtime/dom.mjs');
  const doc=new Document(),root=doc.createElement('root'),branch=doc.createElement('branch');doc.append(root);root.append(branch);
  let calls=0,received=[];const observer=new MutationObserver(function(records,who){received=records;assert.equal(this,observer);assert.equal(who,observer);});
  observer.observe(root,{attributes:true,subtree:true});
  for(const key of ['__enqueue','__cb','takeRecords']) Object.defineProperty(observer,key,{configurable:true,get(){calls++;throw Error('guest');}});
  Object.defineProperty(branch,'parentNode',{configurable:true,get(){calls++;throw Error('guest');}});
  branch.setAttribute('data-x','1');assert.equal(calls,0);await Promise.resolve();
  assert.equal(calls,0);assert.equal(received.length,1);assert.equal(received[0].target,branch);
});

test('transient observer registration ignores inherited metadata getters', async () => {
  const {MutationObserver}=await import('../src/runtime/dom.mjs');
  const doc=new Document(),root=doc.createElement('root'),branch=doc.createElement('branch');doc.append(root);root.append(branch);
  const observer=new MutationObserver(()=>{});observer.observe(root,{childList:true,subtree:true});let calls=0;
  const keys=['source','transientTargets','document'],old=keys.map(key=>Object.getOwnPropertyDescriptor(Object.prototype,key));
  try {
    for(const key of keys) Object.defineProperty(Object.prototype,key,{__proto__:null,configurable:true,get(){calls++;throw Error('guest');},set(){calls++;throw Error('guest');}});
    root.removeChild(branch);assert.equal(calls,0);
  } finally {for(let i=0;i<keys.length;i++){if(old[i])Object.defineProperty(Object.prototype,keys[i],old[i]);else delete Object.prototype[keys[i]];}}
});

test('MutationObserver keeps a private attribute filter for later delivery', async () => {
  const {MutationObserver}=await import('../src/runtime/dom.mjs');
  const doc=new Document(),root=doc.createElement('root');doc.append(root);let received=[];
  const observer=new MutationObserver(records=>{received=records;});const filter=['data-x'];observer.observe(root,{attributes:true,attributeFilter:filter});
  filter[0]='data-y';const original=Array.prototype.includes;let calls=0;
  try { Array.prototype.includes=function(){calls++;throw Error('guest');};root.setAttribute('data-x','1'); }
  finally { Array.prototype.includes=original; }
  await Promise.resolve();assert.equal(calls,0);assert.equal(received.length,1);assert.equal(received[0].attributeName,'data-x');
});

test('MutationObserver options follow Chrome conversion order and iterable rules', async () => {
  const {MutationObserver}=await import('../src/runtime/dom.mjs');
  const doc=new Document(),root=doc.createElement('root');doc.append(root);const seen=[],options={};
  for(const key of ['childList','subtree','attributes','attributeFilter','attributeOldValue','characterData','characterDataOldValue'])
    Object.defineProperty(options,key,{get(){seen.push(key);return key==='childList' ? true : undefined;}});
  new MutationObserver(()=>{}).observe(root,options);
  assert.deepEqual(seen,['attributeFilter','attributeOldValue','attributes','characterData','characterDataOldValue','childList','subtree']);
  for(const filter of [null,false,{}, {0:'id',length:1}, [Symbol()]])
    assert.throws(()=>new MutationObserver(()=>{}).observe(root,{attributes:true,attributeFilter:filter}),TypeError);
  assert.doesNotThrow(()=>new MutationObserver(()=>{}).observe(root,{attributes:true,attributeFilter:['id']}));
});

test('observer registration uses the target owner after filter conversion reentry', async () => {
  const {MutationObserver}=await import('../src/runtime/dom.mjs');
  const first=new Document(),second=new Document(),root=first.createElement('root');first.append(root);let received=[];
  const observer=new MutationObserver(records=>{received=records;});
  observer.observe(root,{attributes:true,attributeFilter:[{toString(){second.adoptNode(root);return 'data-x';}}]});
  root.setAttribute('data-x','1');await Promise.resolve();
  assert.equal(root.ownerDocument,second);assert.equal(received.length,1);assert.equal(received[0].target,root);
});

test('mutation version tracking bypasses a poisoned public version getter', async () => {
  const {ensureCssState,cssStateSnapshot}=await import('../src/runtime/css-invalidation.mjs');
  const doc=new Document(),root=doc.createElement('root');doc.append(root);ensureCssState(doc);let calls=0;
  Object.defineProperty(doc,'__version',{configurable:true,get(){calls++;throw Error('guest');}});
  root.setAttribute('data-x','1');assert.equal(calls,0);assert.equal(cssStateSnapshot(doc),null);assert.equal(calls,0);
  delete doc.__version;assert.notEqual(cssStateSnapshot(doc),null);
});

test('observed text replacement does not call an overridden Array slice', async () => {
  const {MutationObserver}=await import('../src/runtime/dom.mjs');
  const doc=new Document(),root=doc.createElement('root');doc.append(root);root.append(doc.createElement('old'));
  const observer=new MutationObserver(()=>{});observer.observe(root,{childList:true});
  const original=Array.prototype.slice;let calls=0;
  try {Array.prototype.slice=function(){calls++;throw Error('guest slice');};root.textContent='new';}
  finally {Array.prototype.slice=original;}
  const records=observer.takeRecords();assert.equal(calls,0);assert.equal(records.length,1);assert.equal(records[0].removedNodes.length,1);
});
test('native sibling and parentElement getters ignore shadowed tree properties',()=>{
 const doc=new Document(),parent=doc.createElement('div'),a=doc.createElement('i'),b=doc.createElement('i');parent.append(a,b);
 const proto=Node.prototype;
 const nativeNext=Object.getOwnPropertyDescriptor(proto,'nextSibling').get;
 const nativePrevious=Object.getOwnPropertyDescriptor(proto,'previousSibling').get;
 const nativeParent=Object.getOwnPropertyDescriptor(proto,'parentElement').get;
 let calls=0;Object.defineProperty(a,'parentNode',{get(){calls++;throw Error('parent');}});Object.defineProperty(b,'parentNode',{get(){calls++;throw Error('parent');}});Object.defineProperty(parent,'nodeType',{get(){calls++;throw Error('type');}});
 assert.equal(nativeNext.call(a),b);assert.equal(nativePrevious.call(b),a);assert.equal(nativeParent.call(a),parent);assert.equal(calls,0);
 for(const getter of [nativeNext,nativePrevious,nativeParent])assert.throws(()=>getter.call({}),TypeError);
 const fragment=doc.createDocumentFragment(),child=doc.createElement('i');fragment.append(child);assert.equal(nativeParent.call(child),null);
});
test('cycle checks use private light and shadow ancestry',()=>{
 const doc=new Document(),root=doc.createElement('root'),child=doc.createElement('child'),leaf=doc.createElement('leaf');root.append(child);child.append(leaf);
 let calls=0;Object.defineProperty(child,'parentNode',{get(){calls++;return null;}});
 assert.throws(()=>leaf.append(root),{name:'HierarchyRequestError'});assert.equal(calls,0);assert.equal(root.firstChild,child);assert.equal(child.firstChild,leaf);
 const host=doc.createElement('div'),shadow=host.attachShadow({mode:'closed'}),inside=doc.createElement('span');shadow.append(inside);
 Object.defineProperty(shadow,'host',{get(){calls++;return null;}});assert.throws(()=>inside.append(host),{name:'HierarchyRequestError'});assert.equal(calls,0);assert.equal(shadow.firstChild,inside);
});
test('insertBefore and appendChild use private links and captured removal',()=>{
 const doc=new Document(),a=doc.createElement('a'),b=doc.createElement('b'),moving=doc.createElement('i'),ref=doc.createElement('u');a.append(moving);b.append(ref);let calls=0;
 Object.defineProperty(moving,'parentNode',{get(){calls++;throw Error('parent');}});Object.defineProperty(moving,'nodeType',{get(){calls++;throw Error('type');}});
 Object.defineProperty(ref,'parentNode',{get(){calls++;throw Error('ref parent');}});Object.defineProperty(a,'removeChild',{value(){calls++;throw Error('remove');}});
 assert.equal(Node.prototype.insertBefore.call(b,moving,ref),moving);assert.equal(calls,0);assert.equal(a.firstChild,null);assert.equal(b.firstChild,moving);assert.equal(b.lastChild,ref);
 Object.defineProperty(b,'insertBefore',{value(){calls++;throw Error('insert');}});const added=doc.createElement('x');assert.equal(Node.prototype.appendChild.call(b,added),added);assert.equal(calls,0);
 for(const run of [()=>Node.prototype.insertBefore.call(b,added),()=>Node.prototype.insertBefore.call(b,{},null),()=>Node.prototype.insertBefore.call(b,added,{}),()=>Node.prototype.appendChild.call(b)])assert.throws(run,TypeError);
});
test('document insertion uses private reference and old-parent links',()=>{
 const a=new Document(),b=new Document(),moving=a.createComment('moving'),ref=b.createComment('ref');a.appendChild(moving);b.appendChild(ref);let calls=0;
 Object.defineProperty(moving,'parentNode',{get(){calls++;throw Error('parent');}});Object.defineProperty(ref,'parentNode',{get(){calls++;throw Error('ref parent');}});Object.defineProperty(a,'removeChild',{value(){calls++;throw Error('remove');}});
 assert.equal(Node.prototype.insertBefore.call(b,moving,ref),moving);assert.equal(calls,0);assert.equal(a.firstChild,null);assert.equal(b.firstChild,moving);assert.equal(b.lastChild,ref);
});
test('fragment insertion uses private brands and captured child removal',()=>{
 const doc=new Document(),parent=doc.createElement('p'),frag=doc.createDocumentFragment(),one=doc.createElement('a'),two=doc.createElement('b');frag.append(one,two);let calls=0;
 Object.defineProperty(frag,'nodeType',{get(){calls++;throw Error('type');}});Object.defineProperty(frag,'removeChild',{value(){calls++;throw Error('remove');}});
 assert.equal(Node.prototype.appendChild.call(parent,frag),frag);assert.equal(calls,0);assert.equal(parent.firstChild,one);assert.equal(parent.lastChild,two);assert.equal(frag.firstChild,null);
});
test('fragment batch insertion bypasses overridden parent methods',()=>{
 const doc=new Document(),parent=doc.createElement('p'),frag=doc.createDocumentFragment(),one=doc.createElement('a'),two=doc.createElement('b');frag.append(one,two);let calls=0;
 Object.defineProperty(parent,'insertBefore',{value(){calls++;throw Error('insert');}});Object.defineProperty(parent,'__touch',{value(){calls++;throw Error('touch');}});Object.defineProperty(frag,'__touch',{value(){calls++;throw Error('touch');}});
 assert.equal(Node.prototype.appendChild.call(parent,frag),frag);assert.equal(calls,0);assert.equal(parent.firstChild,one);assert.equal(parent.lastChild,two);assert.equal(frag.firstChild,null);
});
test('owner getter cannot reenter removal into a cyclic tree',async()=>{
 const {spawnSync}=await import('node:child_process');const path=new URL('./fixtures/private-tree-reentry.mjs',import.meta.url);
 const result=spawnSync(process.execPath,[path.pathname],{encoding:'utf8',timeout:5000});
 assert.equal(result.error,undefined);assert.equal(result.status,0,result.stderr);
 const row=JSON.parse(result.stdout);assert.equal(row.error,null);assert.equal(row.calls,0);assert.equal(row.detached,false);assert.equal(row.destinationInside,false);
});
test('replaceChild uses private links and captured tree methods',()=>{
 const doc=new Document(),parent=doc.createElement('p'),old=doc.createElement('a'),moving=doc.createElement('b'),tail=doc.createElement('i');parent.append(old,moving,tail);let calls=0;
 for(const [object,key] of [[old,'parentNode'],[old,'nextSibling'],[moving,'nextSibling']])Object.defineProperty(object,key,{get(){calls++;throw Error(key);}});
 for(const key of ['removeChild','insertBefore'])Object.defineProperty(parent,key,{value(){calls++;throw Error(key);}});
 assert.equal(Node.prototype.replaceChild.call(parent,moving,old),old);assert.equal(calls,0);assert.equal(parent.firstChild,moving);assert.equal(parent.lastChild,tail);
 for(const run of [()=>Node.prototype.replaceChild.call(parent,moving),()=>Node.prototype.replaceChild.call(parent,{},tail),()=>Node.prototype.replaceChild.call(parent,moving,{})])assert.throws(run,TypeError);
});
test('owner getter cannot remove an insertion reference',()=>{
 const doc=new Document(),old=doc.createElement('old'),moving=doc.createElement('i'),destination=doc.createElement('div'),ref=doc.createElement('b');old.append(moving);destination.append(ref);let calls=0;
 Object.defineProperty(old,'ownerDocument',{get(){if(++calls===1)destination.removeChild(ref);return doc;}});
 assert.equal(Node.prototype.insertBefore.call(destination,moving,ref),moving);assert.equal(calls,0);assert.equal(destination.firstChild,moving);assert.equal(destination.lastChild,ref);assert.equal(Node.prototype.contains.call(old,moving),false);
});
test('isConnected and getRootNode use private shadow-including ancestry',()=>{
 const doc=new Document().implementation.createHTMLDocument(''),host=doc.createElement('div'),shadow=host.attachShadow({mode:'closed'}),child=doc.createElement('i');shadow.append(child);doc.body.append(host);let calls=0;
 for(const [object,key] of [[host,'parentNode'],[shadow,'host'],[child,'parentNode']])Object.defineProperty(object,key,{get(){calls++;throw Error(key);}});
 const connected=Object.getOwnPropertyDescriptor(Node.prototype,'isConnected').get,root=Node.prototype.getRootNode;
 assert.equal(connected.call(child),true);assert.equal(root.call(child),shadow);assert.equal(root.call(child,{composed:true}),doc);assert.equal(calls,0);
 for(const value of [0,'x',true,Symbol('x')])assert.throws(()=>root.call(child,value),TypeError);
 assert.throws(()=>root.call({}, {get composed(){calls++;throw Error('option');}}),TypeError);assert.equal(calls,0);
 const second=new Document(),parent=second.createElement('p'),node=second.createElement('i');second.append(parent);parent.append(node);
 assert.equal(root.call(node,{get composed(){second.removeChild(parent);return true;}}),parent);
});
test('native cache reader returns frozen snapshots that refresh on inflation',async()=>{
 const {readNativeCssCache}=await import('../src/runtime/dom.mjs');const {getParser}=await import('../src/runtime/parser.mjs');const doc=new Document();doc.__load(getParser().parseBuffer('<body><div>text</div></body>'));
 const before=readNativeCssCache(doc);assert.equal(Object.isFrozen(before),true);assert.equal(readNativeCssCache(doc),before);
 const root=doc.documentElement,after=readNativeCssCache(doc);assert.notEqual(after,before);assert.equal(after[root.__idx],root);assert.throws(()=>{after[root.__idx]=null;},TypeError);
});
test('legacy observer enqueue uses private queue and rejects forged receivers',async()=>{
 const {MutationObserver}=await import('../src/runtime/dom.mjs');const observer=new MutationObserver(()=>{}),record={type:'childList'};
 MutationObserver.prototype.__enqueue.call(observer,record);assert.deepEqual(observer.takeRecords(),[record]);assert.deepEqual(observer.takeRecords(),[]);
 assert.throws(()=>MutationObserver.prototype.__enqueue.call({},record),TypeError);
});
test('private CSS readers reject unknown prototypes and invalid cache indices without traps',async()=>{
 const {readNativeCssCache,readNativeCssCacheEntry,readNativeCssParent}=await import('../src/runtime/dom.mjs');const doc=new Document();
 for(const index of [-1,1.5,NaN,Infinity,'0'])assert.throws(()=>readNativeCssCacheEntry(doc,index),TypeError);
 const node=doc.createElement('x'),old=Object.getPrototypeOf(node);let calls=0;
 const unknown=new Proxy(old,{getPrototypeOf(){calls++;throw Error('prototype trap');},getOwnPropertyDescriptor(){calls++;throw Error('descriptor trap');}});
 try{Object.setPrototypeOf(node,unknown);assert.throws(()=>readNativeCssParent(node),/Unknown node prototype/);assert.equal(calls,0);}
 finally{Object.setPrototypeOf(node,old);}
 const previous=Object.getPrototypeOf(doc),proxy=new Proxy(previous,{getPrototypeOf(){calls++;throw Error('prototype trap');},getOwnPropertyDescriptor(){calls++;throw Error('descriptor trap');}});
 try{Object.setPrototypeOf(doc,proxy);assert.throws(()=>readNativeCssCache(doc),/Unknown document prototype/);assert.equal(calls,0);}
 finally{Object.setPrototypeOf(doc,previous);}
});
test('private ancestry walks handle deep valid trees and reject deep cycles',()=>{
 const doc=new Document(),root=doc.createElement('r');doc.append(root);let node=root;
 for(let i=0;i<80;i++){const child=doc.createElement('x');node.appendChild(child);node=child;}
 assert.equal(Node.prototype.getRootNode.call(node),doc);assert.equal(Object.getOwnPropertyDescriptor(Node.prototype,'isConnected').get.call(node),true);
 assert.throws(()=>Node.prototype.appendChild.call(node,root),{name:'HierarchyRequestError'});assert.equal(root.contains(node),true);
});


test('remove uses private parent and captured removal method', () => {
  const doc = new Document(), parent = doc.createElement('p'), child = doc.createElement('i');
  parent.append(child); let calls = 0;
  Object.defineProperty(child, 'parentNode', {configurable:true, get(){calls++; throw Error('guest');}});
  parent.removeChild = () => {calls++; throw Error('guest');};
  child.remove();
  assert.equal(parent.childNodes.length, 0);
  assert.equal(calls, 0);
  assert.throws(() => Node.prototype.remove.call({}), TypeError);
  child.remove();
});

test('custom-element removal does not consult the parent isConnected getter', async () => {
  const {createEnvironment} = await import('../src/runtime/index.mjs');
  const {document, window} = createEnvironment('<body></body>');
  let calls = 0, disconnected = 0;
  window.customElements.define('x-private-parent', class extends window.HTMLElement {
    disconnectedCallback() { disconnected++; }
  });
  const parent = document.createElement('div'), child = document.createElement('x-private-parent');
  document.body.append(parent); parent.append(child);
  Object.defineProperty(parent, 'isConnected', {configurable:true, get(){calls++; throw Error('guest');}});
  child.remove();
  assert.equal(parent.childNodes.length, 0);
  assert.equal(disconnected, 1);
  const detached = document.createElement('div'), detachedChild = document.createElement('x-private-parent');
  detached.append(detachedChild);
  Object.defineProperty(detached, 'isConnected', {configurable:true, get(){calls++; throw Error('guest');}});
  detachedChild.remove();
  assert.equal(disconnected, 1);
  const host = document.createElement('section'); document.body.append(host);
  const shadow = host.attachShadow({mode:'closed'}), shadowChild = document.createElement('x-private-parent');
  shadow.append(shadowChild);
  Object.defineProperty(shadow, 'isConnected', {configurable:true, get(){calls++; throw Error('guest');}});
  shadowChild.remove();
  assert.equal(disconnected, 2);
  assert.equal(calls, 0);
});


test('NodeList iterators do not call replaced Array methods', () => {
  const doc = new Document(), root = doc.createElement('div'), first = doc.createElement('i');
  root.append(first); const list = root.childNodes, oldEntries = Array.prototype.entries, oldKeys = Array.prototype.keys, oldValues = Array.prototype.values;
  let calls = 0, entries, keys, values;
  try {
    Array.prototype.entries = Array.prototype.keys = Array.prototype.values = () => { calls++; throw Error('guest'); };
    entries = list.entries(); keys = list.keys(); values = list.values();
  } finally { Array.prototype.entries = oldEntries; Array.prototype.keys = oldKeys; Array.prototype.values = oldValues; }
  const second = doc.createElement('b'); root.append(second);
  assert.deepEqual(entries.next().value, [0, first]);
  assert.equal(keys.next().value, 0); assert.equal(values.next().value, first);
  assert.deepEqual(entries.next().value, [1, second]);
  assert.equal(keys.next().value, 1); assert.equal(values.next().value, second);
  assert.equal(calls, 0);
});

test('removal focus cleanup skips forged focus data and methods', async () => {
  const doc = new Document(), old = doc.createElement('old'), moved = doc.createElement('a'), dest = doc.createElement('b');
  old.append(moved); let calls = 0;
  doc.__active = {get isConnected(){calls++; moved.append(dest); return true;}};
  dest.appendChild(moved);
  assert.equal(calls, 0); assert.equal(moved.parentNode, dest);
  const {createEnvironment} = await import('../src/runtime/index.mjs');
  const env = createEnvironment('<body><input></body>'), input = env.document.body.firstElementChild;
  input.focus();
  Object.defineProperty(input, 'isConnected', {configurable:true, get(){calls++; throw Error('guest');}});
  env.document.__setActive = () => {calls++; throw Error('guest');};
  input.remove();
  assert.equal(env.document.activeElement, env.document.body);
  assert.equal(calls, 0);
});

test('replaceChildren ignores parent isConnected overrides for custom reactions', async () => {
  const {createEnvironment} = await import('../src/runtime/index.mjs');
  const {document, window} = createEnvironment('<body></body>');
  let calls = 0, disconnected = 0;
  window.customElements.define('x-private-replace', class extends window.HTMLElement {
    disconnectedCallback() { disconnected++; }
  });
  const parent = document.createElement('div'), child = document.createElement('x-private-replace');
  document.body.append(parent); parent.append(child);
  Object.defineProperty(parent, 'isConnected', {configurable:true, get(){calls++; throw Error('guest');}});
  parent.replaceChildren();
  assert.equal(parent.childNodes.length, 0); assert.equal(disconnected, 1); assert.equal(calls, 0);
});

test('replaceChildren ignores overridden tree helper methods', () => {
  const doc = new Document(), parent = doc.createElement('p'), old = doc.createElement('i'), next = doc.createElement('b');
  parent.append(old); let calls = 0;
  for(const name of ['__detachKids','__touch','appendChild'])
    Object.defineProperty(parent, name, {configurable:true, get(){calls++; throw Error('guest');}});
  parent.replaceChildren(next);
  assert.equal(parent.firstChild, next); assert.equal(old.parentNode, null); assert.equal(calls, 0);
});

test('replaceChildren ignores patched array map and text factory', () => {
  const doc = new Document(), parent = doc.createElement('p'), node = doc.createElement('i');
  const oldMap = Array.prototype.map; let calls = 0;
  Object.defineProperty(doc, 'createTextNode', {configurable:true, get(){calls++; throw Error('guest');}});
  try {
    Array.prototype.map = () => {calls++; throw Error('guest');};
    parent.replaceChildren(node, 'text');
  } finally { Array.prototype.map = oldMap; }
  assert.equal(parent.firstChild, node); assert.equal(parent.lastChild.data, 'text'); assert.equal(calls, 0);
});

test('single-node replacement skips patched Array map', () => {
  const doc = new Document(), parent = doc.createElement('p'), node = doc.createElement('i');
  const oldMap = Array.prototype.map; let calls = 0;
  try { Array.prototype.map = () => {calls++; throw Error('guest');}; parent.replaceChildren(node); }
  finally { Array.prototype.map = oldMap; }
  assert.equal(parent.firstChild, node); assert.equal(calls, 0);
});

test('namespace lookup does not invoke inherited attribute-storage setters', () => {
  const doc = new Document(), element = doc.createElement('x');
  const prototype = Object.getPrototypeOf(element), old = Object.getOwnPropertyDescriptor(prototype, '__attrs');
  let calls = 0, result;
  delete element.__attrs;
  try {
    Object.defineProperty(prototype, '__attrs', {configurable:true, set(){calls++; throw Error('guest');}});
    result = element.lookupNamespaceURI(null);
  } finally { if(old)Object.defineProperty(prototype,'__attrs',old);else delete prototype.__attrs; }
  assert.equal(result, null); assert.equal(calls, 0);
});

test('native CSS document readers reject forged storage without running getters', async () => {
  const runtime = await import('../src/runtime/dom.mjs'), doc = new Document(); let calls = 0;
  for (const [field, read] of [
    ['__cache',runtime.readNativeCssCache], ['__buf',runtime.readNativeCssDocumentBuffer],
    ['__inert',runtime.readNativeCssInert], ['__version',runtime.readNativeCssVersion],
  ]) {
    assert.throws(()=>read({}),TypeError,field);
    Object.defineProperty(doc,field,{configurable:true,get(){calls++;throw Error('guest');}});
    assert.throws(()=>read(doc),TypeError,field);
    delete doc[field];
  }
  const prototype=Object.getPrototypeOf(doc),proxy=new Proxy(prototype,{getOwnPropertyDescriptor(){calls++;throw Error('guest');},getPrototypeOf(){calls++;throw Error('guest');}});
  try { Object.setPrototypeOf(doc,proxy); assert.throws(()=>runtime.readNativeCssCache(doc),TypeError); }
  finally { Object.setPrototypeOf(doc,prototype); }
  assert.equal(calls,0);
});

test('namespace lookup ignores locked or accessor public attribute storage without calls', () => {
  const doc=new Document(); let calls=0;
  const accessor=doc.createElement('x');
  Object.defineProperty(accessor,'__attrs',{configurable:true,get(){calls++;throw Error('guest');}});
  assert.equal(accessor.lookupNamespaceURI(null),null);
  const locked=doc.createElement('x');
  Object.defineProperty(locked,'__attrs',{value:undefined,writable:false,configurable:true});
  assert.equal(locked.lookupNamespaceURI(null),null);
  const writable=doc.createElement('x');
  Object.defineProperty(writable,'__attrs',{value:undefined,writable:true,configurable:false});
  assert.equal(writable.lookupNamespaceURI(null),null);
  assert.equal(Object.getOwnPropertyDescriptor(writable,'__attrs').configurable,false);
  assert.equal(calls,0);
});

test('borrowed tree operations reject forged and proxy receivers without traps', () => {
  const doc = new Document(), child = doc.createElement('x'); let calls = 0;
  const proxy = new Proxy(child, {get(){calls++;throw Error('guest');},getPrototypeOf(){calls++;throw Error('guest');}});
  for (const receiver of [{}, proxy, null, 3]) {
    assert.throws(()=>Node.prototype.appendChild.call(receiver,child),TypeError);
    assert.throws(()=>Node.prototype.insertBefore.call(receiver,child,null),TypeError);
    assert.throws(()=>Node.prototype.replaceChild.call(receiver,child,child),TypeError);
    assert.throws(()=>Node.prototype.remove.call(receiver),TypeError);
    assert.throws(()=>Node.prototype.getRootNode.call(receiver),TypeError);
  }
  assert.equal(calls,0);
});
test('tree operations reject missing and forged child arguments before mutation', () => {
  const doc=new Document(),parent=doc.createElement('p'),child=doc.createElement('i');
  parent.append(child); let calls=0;
  const proxy=new Proxy(child,{get(){calls++;throw Error('guest');}});
  for(const arg of [{},proxy,undefined]) {
    assert.throws(()=>parent.appendChild(arg),TypeError);
    assert.throws(()=>parent.insertBefore(arg,null),TypeError);
    assert.throws(()=>parent.replaceChild(arg,child),TypeError);
  }
  assert.throws(()=>parent.appendChild(),TypeError);
  assert.throws(()=>parent.insertBefore(child),TypeError);
  assert.throws(()=>parent.replaceChild(child),TypeError);
  assert.equal(parent.firstChild,child);assert.equal(calls,0);
});

test('invalid parser parent edges do not publish partial children', async () => {
  const {createEnvironment}=await import('../src/runtime/index.mjs');
  const source=createEnvironment('<body><a></a><b></b></body>').document, soa=source.__buf.soa;
  const html=soa.firstChild[0], body=soa.nextSib[soa.firstChild[html]], first=soa.firstChild[body], second=soa.nextSib[first];
  const parents=new Int32Array(soa.nodeType.length).fill(-1);
  for(let i=0;i<parents.length;i++)for(let child=soa.firstChild[i];child!==-1;child=soa.nextSib[child])parents[child]=i;
  parents[second]=0;
  const old=soa.parent, doc=new Document();
  try {soa.parent=parents;doc.__load(soa);} finally {if(old===undefined)delete soa.parent;else soa.parent=old;}
  const bodyNode=doc.body, firstNode=doc.__nodeAt(first);
  assert.throws(()=>bodyNode.__children(),/Invalid parser parent edge/);
  assert.equal(firstNode.parentNode,null);assert.equal(bodyNode.__kids,null);
});

test('invalid tree reference and parent leave genuine children untouched', () => {
  const doc=new Document(),parent=doc.createElement('p'),child=doc.createElement('i'),foreign=doc.createElement('b');
  parent.append(child);
  assert.throws(()=>parent.insertBefore(doc.createElement('em'),foreign),error=>error.name==='NotFoundError');
  assert.throws(()=>parent.replaceChild(doc.createElement('em'),foreign),error=>error.name==='NotFoundError');
  assert.throws(()=>child.appendChild(doc.implementation.createDocumentType('html','','')),error=>error.name==='HierarchyRequestError');
  const text=doc.createTextNode('x');
  assert.throws(()=>text.insertBefore(child,null),error=>error.name==='HierarchyRequestError');
  assert.equal(parent.firstChild,child);assert.equal(child.parentNode,parent);
});
test('getRootNode validates options without reading forged receivers', () => {
  const doc=new Document(),node=doc.createElement('p');let calls=0;
  const options={get composed(){calls++;return true;}};
  assert.throws(()=>Node.prototype.getRootNode.call({},options),TypeError);assert.equal(calls,0);
  assert.throws(()=>node.getRootNode('invalid'),TypeError);
  assert.equal(node.getRootNode(options),node);assert.equal(calls,1);
});

test('append and prepend ignore public map and text factory hooks', () => {
  const doc=new Document(),parent=doc.createElement('p'),a=doc.createElement('a'),b=doc.createElement('b');
  const oldMap=Array.prototype.map;let calls=0;
  Object.defineProperty(doc,'createTextNode',{configurable:true,get(){calls++;throw Error('guest');}});
  try {
    Array.prototype.map=()=>{calls++;throw Error('guest');};
    parent.append(a,'tail');parent.prepend(b,'head');
  } finally {Array.prototype.map=oldMap;}
  assert.equal(parent.firstChild,b);assert.equal(parent.lastChild.data,'tail');assert.equal(calls,0);
});

test('native CSS document readers reject replaced prototype accessors without invoking them', async () => {
  const runtime=await import('../src/runtime/dom.mjs'), doc=new Document();let calls=0;
  for(const [field, check, read] of [
    ['__cache',runtime.nativeCssCacheAccessorIsOriginal,runtime.readNativeCssCache],
    ['__buf',runtime.nativeCssDocumentBufferAccessorIsOriginal,runtime.readNativeCssDocumentBuffer],
    ['__inert',runtime.nativeCssInertAccessorIsOriginal,runtime.readNativeCssInert],
    ['__version',runtime.nativeCssVersionAccessorIsOriginal,runtime.readNativeCssVersion],
  ]) {
    const saved=Object.getOwnPropertyDescriptor(Document.prototype,field);
    try {
      Object.defineProperty(Document.prototype,field,{...saved,get(){calls++;throw Error('guest');}});
      assert.equal(check(),false,field);assert.throws(()=>read(doc),TypeError,field);
    } finally {Object.defineProperty(Document.prototype,field,saved);}
    assert.equal(check(),true,field);
  }
  assert.equal(calls,0);
});

test('detached ChildNode methods do not read an overridden parent getter', () => {
  const doc=new Document(),node=doc.createElement('x');let calls=0;
  Object.defineProperty(node,'parentNode',{configurable:true,get(){calls++;throw Error('guest');}});
  node.before('a');node.after('b');node.replaceWith('c');
  assert.equal(calls,0);
  assert.throws(()=>node.before(Symbol('bad')),TypeError);
  assert.equal(calls,0);
});

test('connected ChildNode methods do not consult public tree links', () => {
  const doc=new Document();let calls=0;
  for(const method of ['before','after','replaceWith']) {
    const parent=doc.createElement('p'),node=doc.createElement('i');parent.append(node);
    for(const key of ['parentNode','ownerDocument','previousSibling','nextSibling'])
      Object.defineProperty(node,key,{configurable:true,get(){calls++;throw Error('guest');}});
    node[method]('x');
    assert.equal(parent.textContent,'x');
  }
  assert.equal(calls,0);
});

test('ChildNode methods skip patched Array map and includes', () => {
  const doc=new Document(), oldMap=Array.prototype.map, oldIncludes=Array.prototype.includes;let calls=0;
  const parents=[];
  for(const method of ['before','after','replaceWith']) {
    const parent=doc.createElement('p'),node=doc.createElement('i');parent.append(node);parents.push(parent);
    try {
      Array.prototype.map=Array.prototype.includes=()=>{calls++;throw Error('guest');};
      node[method]('x');
    } finally {Array.prototype.map=oldMap;Array.prototype.includes=oldIncludes;}
  }
  assert.deepEqual(parents.map(parent=>parent.textContent),['x','x','x']);assert.equal(calls,0);
});

test('removal does not invoke accessor or locked focus storage', () => {
  for(const mode of ['accessor','locked']) {
    const doc=new Document(),parent=doc.createElement('p'),node=doc.createElement('i');let calls=0;
    parent.append(node);
    if(mode==='accessor')Object.defineProperty(doc,'__active',{configurable:true,get(){calls++;throw Error('guest');}});
    else Object.defineProperty(doc,'__active',{configurable:true,writable:false,value:node});
    node.remove();
    assert.equal(parent.firstChild,null);assert.equal(calls,0);
  }
});

test('removeChild validates node arguments and missing children before mutation', () => {
  const doc=new Document(),parent=doc.createElement('p'),child=doc.createElement('i'),foreign=doc.createElement('b');
  parent.append(child);let calls=0;
  const proxy=new Proxy(child,{get(){calls++;throw Error('guest');}});
  for(const arg of [null,undefined,{},proxy]) assert.throws(()=>parent.removeChild(arg),TypeError);
  assert.throws(()=>parent.removeChild(),TypeError);
  assert.throws(()=>parent.removeChild(foreign),error=>error.name==='NotFoundError');
  assert.throws(()=>Node.prototype.removeChild.call({},child),TypeError);
  assert.equal(parent.firstChild,child);assert.equal(calls,0);
});

test('replaceChildren validates hierarchy without consulting public owner', () => {
  const doc=new Document(),parent=doc.createElement('p'),doctype=doc.implementation.createDocumentType('html','','');let calls=0;
  Object.defineProperty(parent,'ownerDocument',{configurable:true,get(){calls++;throw Error('guest');}});
  assert.throws(()=>parent.replaceChildren(doctype),error=>error.name==='HierarchyRequestError');
  assert.equal(calls,0);assert.equal(parent.firstChild,null);assert.equal(doctype.parentNode,null);
});

test('replaceChildren rejects forged receiver before argument conversion', () => {
  let calls=0;const value={toString(){calls++;return 'x';}};
  assert.throws(()=>new Document().createElement('x').replaceChildren.call({},value),TypeError);
  assert.equal(calls,0);
});

test('variadic tree methods reject forged receivers before conversion', () => {
  const doc=new Document(),node=doc.createElement('x');let calls=0;
  for(const name of ['append','prepend','before','after','replaceWith']) {
    const value={toString(){calls++;return 'x';}};
    assert.throws(()=>node[name].call({},value),TypeError,name);
  }
  assert.equal(calls,0);
});

test('append and prepend validate hierarchy without public owner getters', () => {
  const doc=new Document();let calls=0;
  for(const name of ['append','prepend']) {
    const parent=doc.createElement('p'),doctype=doc.implementation.createDocumentType('html','','');
    Object.defineProperty(parent,'ownerDocument',{configurable:true,get(){calls++;throw Error('guest');}});
    assert.throws(()=>parent[name](doctype),error=>error.name==='HierarchyRequestError');
    assert.equal(parent.firstChild,null);assert.equal(doctype.parentNode,null);
  }
  assert.equal(calls,0);
});

test('variadic mixin methods reject cross-interface receivers before conversion', () => {
  const doc=new Document(),element=doc.createElement('p'),text=doc.createTextNode(''),comment=doc.createComment(''),doctype=doc.implementation.createDocumentType('html','',''),fragment=doc.createDocumentFragment();
  const cases=[
    [element.before,[text,comment,doctype,fragment,doc]],
    [text.before,[element,doctype,fragment,doc]],
    [doctype.before,[element,text,comment,fragment,doc]],
    [element.append,[text,comment,doctype,fragment,doc]],
    [fragment.append,[element,text,comment,doctype,doc]],
    [doc.append,[element,text,comment,doctype,fragment]],
  ];let calls=0;
  for(const [method,receivers] of cases)for(const receiver of receivers)
    assert.throws(()=>method.call(receiver,{toString(){calls++;return 'x';}}),TypeError);
  assert.equal(calls,0);
});

test('variadic mixin brands admit genuine subclass receivers', () => {
  const doc=new Document(),text=doc.createTextNode(''),comment=doc.createComment(''),host=doc.createElement('div'),shadow=host.attachShadow({mode:'closed'});
  assert.doesNotThrow(()=>text.before.call(comment));
  assert.doesNotThrow(()=>doc.createDocumentFragment().append.call(shadow));
});

test('replaceChildren lives on ParentNode interfaces with matching brands', () => {
  const doc=new Document(),element=doc.createElement('p'),fragment=doc.createDocumentFragment(),text=doc.createTextNode('');let calls=0;
  assert.equal(Object.hasOwn(Node.prototype,'replaceChildren'),false);
  assert.equal(text.replaceChildren,undefined);
  for(const [object,receiver] of [[element,doc],[doc,fragment],[fragment,element]]) {
    const descriptor=Object.getOwnPropertyDescriptor(Object.getPrototypeOf(object),'replaceChildren');
    assert.ok(descriptor);assert.equal(descriptor.enumerable,true);assert.equal(descriptor.value.length,0);
    assert.throws(()=>descriptor.value.call(receiver,{toString(){calls++;return 'x';}}),TypeError);
  }
  assert.equal(calls,0);
});
