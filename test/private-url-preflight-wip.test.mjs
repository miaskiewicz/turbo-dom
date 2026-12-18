import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';
import {createWindow} from '../src/runtime/window.mjs';
function pending(convert) { return createEnvironment('<!doctype html><head></head><body></body>',{url:{toString:convert}}); }
function base(document){const element=document.createElement('base');element.setAttribute('href','/safe/');return element;}

test('URL conversion failure leaves the insertion untouched and can be retried',()=>{
 let calls=0,element;const error=Error('conversion');
 const {document,window}=pending(()=>{calls++;assert.equal(element.parentNode,null);if(calls===1)throw error;return'https://example.test/a';});
 element=base(document);const head=document.head, observer=new window.MutationObserver(()=>{});observer.observe(head,{childList:true});
 assert.throws(()=>head.appendChild(element),e=>e===error);assert.equal(head.childNodes.length,0);assert.equal(observer.takeRecords().length,0);
 head.appendChild(element);assert.equal(document.baseURI,'https://example.test/safe/');assert.equal(window.location.href,'https://example.test/a');assert.equal(calls,2);
});
test('insertion rechecks a reference removed during URL conversion before detaching a fragment',()=>{
 let reference;const {document}=pending(()=>{reference.remove();return'https://example.test/a';});
 const head=document.head,fragment=document.createDocumentFragment(),element=base(document);reference=document.createElement('i');head.append(reference);fragment.append(element);
 assert.throws(()=>head.insertBefore(fragment,reference),e=>e.name==='NotFoundError');assert.equal(element.parentNode,fragment);assert.equal(fragment.firstChild,element);assert.equal(head.childNodes.length,0);
});
test('insertion rejects a cycle created during URL conversion',()=>{
 let parent,element;const {document}=pending(()=>{element.appendChild(parent);return'https://example.test/a';});
 parent=document.createElement('section');document.body.append(parent);element=base(document);
 assert.throws(()=>parent.appendChild(element),e=>e.name==='HierarchyRequestError');assert.equal(element.parentNode,null);assert.equal(parent.parentNode,element);assert.equal(parent.childNodes.length,0);
});
test('nested base insertion fails before linking while its URL is resolving',()=>{
 let element,holder,nested;const {document}=pending(()=>{try{holder.appendChild(element);}catch(e){nested=e;}return'https://example.test/a';});
 holder=document.createElement('section');document.body.append(holder);element=base(document);document.head.appendChild(element);
 assert.ok(nested instanceof TypeError);assert.equal(holder.childNodes.length,0);assert.equal(element.parentNode,document.head);
});
test('base attribute conversion happens before the attribute write',()=>{
 const {document}=createEnvironment('<!doctype html><head><base href="/old/"></head><body></body>',{url:'https://old.test/a'});
 const element=document.head.firstElementChild;let seen,calls=0;
 createWindow(document,{url:{toString(){calls++;seen=element.getAttribute('href');return'https://new.test/a';}}});
 element.setAttribute('href','/new/');assert.equal(seen,'/old/');assert.equal(calls,1);assert.equal(document.baseURI,'https://new.test/new/');
});
test('nested base Attr edits fail before the source changes',()=>{
 const {document}=createEnvironment('<!doctype html><head><base href="/old/"></head><body></body>',{url:'https://old.test/a'});
 const element=document.head.firstElementChild,attr=element.getAttributeNode('href');let active=true;
 createWindow(document,{url:{toString(){if(active){active=false;element.removeAttributeNode(attr);element.setAttribute('href','/replacement/');}return'https://new.test/a';}}});
 assert.throws(()=>{attr.value='/detached/';},/resolution reentered/);
 assert.equal(attr.ownerElement,element);assert.equal(attr.value,'/old/');
});

test('removal and replacement paths resolve URL while outgoing base is still linked',()=>{
 for(const mode of ['remove','text','markup','replace','replace-all']) {
  const {document}=createEnvironment('<!doctype html><head><base href="/old/"></head><body></body>',{url:'https://old.test/a'});
  const head=document.head,old=head.firstElementChild,next=base(document);let calls=0;
  createWindow(document,{url:{toString(){calls++;assert.equal(old.parentNode,head,mode);return'https://new.test/a';}}});
  if(mode==='remove')head.removeChild(old);
  else if(mode==='text')head.textContent='';
  else if(mode==='markup')head.innerHTML='<meta name="safe">';
  else if(mode==='replace')head.replaceChild(next,old);
  else head.replaceChildren(next);
  assert.equal(calls,1,mode);assert.equal(old.parentNode,null,mode);
  assert.equal(document.baseURI,mode==='replace' || mode==='replace-all' ? 'https://new.test/safe/' : 'https://new.test/a',mode);
 }
});
test('URL conversion cannot adopt an insertion target unnoticed',()=>{
 let head;const other=createEnvironment().document;
 const {document}=pending(()=>{other.adoptNode(head);return'https://example.test/a';});
 head=document.head;const element=base(document);
 assert.throws(()=>head.appendChild(element),/owner changed|Tree changed/);assert.equal(element.parentNode,null);assert.equal(head.ownerDocument,other);assert.equal(element.ownerDocument,document);
});
test('URL conversion cannot adopt an inserted node unnoticed',()=>{
 let element;const other=createEnvironment().document;
 const {document}=pending(()=>{other.adoptNode(element);return'https://example.test/a';});
 element=base(document);
 assert.throws(()=>document.head.appendChild(element),/Tree changed/);assert.equal(element.parentNode,null);assert.equal(element.ownerDocument,other);assert.equal(document.head.childNodes.length,0);
});
test('Window replacement during URL conversion leaves the insertion unlinked',()=>{
 let document;const env=pending(()=>{createWindow(document,{url:'https://replacement.test/a'});return'https://initial.test/a';});
 document=env.document;const element=base(document);
 assert.throws(()=>document.head.appendChild(element),/Window URL state changed/);assert.equal(element.parentNode,null);assert.equal(document.baseURI,'https://replacement.test/a');
});
test('private URL resolution ignores a public defaultView getter and converts once',()=>{
 let calls=0;const {document,window}=pending(()=>{calls++;return'https://example.test/a';});const element=base(document);
 Object.defineProperty(document,'defaultView',{get(){throw Error('defaultView');}});
 document.head.append(element);assert.equal(document.baseURI,'https://example.test/safe/');assert.equal(window.location.href,'https://example.test/a');assert.equal(window.origin,'https://example.test');assert.equal(calls,1);
});

test('namespaced href mutations cannot affect the active HTML base',()=>{
 const {document,window}=createEnvironment('<!doctype html><head><base href="assets/"></head><body></body>',{url:'https://example.test/old/a'});
 const element=document.head.firstElementChild,before=document.baseURI;window.history.replaceState(null,'','/new/a');
 element.setAttributeNS('urn:x','x:href','https://foreign.test/');assert.equal(document.baseURI,before);assert.equal(element.href,'https://example.test/new/assets/');
 element.removeAttributeNS('urn:x','href');assert.equal(document.baseURI,before);
});
test('prepending multiple nodes resolves before source detach',()=>{
 let source,element;const error=Error('conversion');const {document}=pending(()=>{assert.equal(element.parentNode,source);throw error;});
 source=document.createDocumentFragment();element=base(document);source.append(element);
 assert.throws(()=>document.head.prepend(element,document.createElement('meta')),e=>e===error);
 assert.equal(element.parentNode,source);assert.equal(document.head.childNodes.length,0);
});

test('base-free clear and markup paths keep object URL options lazy',()=>{
 let calls=0;const {document}=pending(()=>{calls++;throw Error('unused');});
 const element=document.createElement('section');document.body.append(element);element.append(document.createElement('i'));element.replaceChildren(document.createElement('b'));element.textContent='plain';element.innerHTML='<i>safe</i>';element.replaceChildren();
 assert.equal(calls,0);assert.equal(element.childNodes.length,0);
});

test('Document insertion revalidates structure after URL conversion',()=>{
 let document;const env=pending(()=>{document.appendChild(document.createElement('p'));return'https://example.test/a';});document=env.document;document.replaceChildren();
 const root=document.createElement('html');root.append(base(document));
 assert.throws(()=>document.appendChild(root),e=>e.name==='HierarchyRequestError');assert.equal(root.parentNode,null);assert.equal(document.firstChild.localName,'p');assert.equal(document.childNodes.length,1);
});
test('Document insertion checks a removed reference before linking',()=>{
 let document,reference;const env=pending(()=>{reference.remove();return'https://example.test/a';});document=env.document;document.replaceChildren();
 reference=document.createComment('ref');document.append(reference);const root=document.createElement('html');root.append(base(document));
 assert.throws(()=>document.insertBefore(root,reference),e=>e.name==='NotFoundError');assert.equal(root.parentNode,null);assert.equal(document.childNodes.length,0);
});
test('a source URL conversion cannot adopt the destination unnoticed',()=>{
 const source=createEnvironment('<!doctype html><head><base href="/old/"></head><body></body>',{url:'https://source.test/a'}).document;
 const destination=createEnvironment().document,other=createEnvironment().document,head=destination.head,element=source.head.firstElementChild;
 createWindow(source,{url:{toString(){other.adoptNode(head);return'https://source.test/new';}}});
 assert.throws(()=>head.appendChild(element),/Tree changed/);assert.equal(element.parentNode,source.head);assert.equal(head.ownerDocument,other);
});
test('an insertion source moved by URL conversion stays at the guest location',()=>{
 const source=createEnvironment('<!doctype html><head><base href="/old/"></head><body></body>',{url:'https://source.test/a'}).document,other=createEnvironment().document;
 const element=source.head.firstElementChild;const {document}=pending(()=>{other.body.appendChild(element);return'https://example.test/a';});
 assert.throws(()=>document.head.appendChild(element),/Tree changed/);assert.equal(element.parentNode,other.body);assert.equal(document.head.childNodes.length,0);
});
test('resolving or replacing one Window cannot hide another pending URL',()=>{
 let first=0,second=0;
 const a=pending(()=>{first++;return'https://a.test/';}),b=pending(()=>{second++;return'https://b.test/';});
 createWindow(a.document,{url:'https://replacement.test/'});
 b.document.head.append(base(b.document));assert.equal(first,0);assert.equal(second,1);assert.equal(b.document.baseURI,'https://b.test/safe/');
 assert.equal(a.window.location.href,'https://a.test/');assert.equal(first,1);assert.equal(a.document.baseURI,'https://replacement.test/');
});

test('Attr attachment rechecks ownership gained during URL conversion',()=>{
 const {document}=createEnvironment('<!doctype html><head><base href="/old/"></head><body></body>',{url:'https://old.test/a'});
 const element=document.head.firstElementChild,other=document.createElement('div'),attr=document.createAttribute('href');attr.value='/new/';
 createWindow(document,{url:{toString(){other.setAttributeNode(attr);return'https://new.test/a';}}});
 assert.throws(()=>element.setAttributeNode(attr),{name:'InUseAttributeError'});
 assert.equal(attr.ownerElement,other);assert.equal(other.getAttribute('href'),'/new/');assert.equal(element.getAttribute('href'),'/old/');
});
test('private URL tokens reject forgeries without touching public fields',async()=>{
 const {createWindowURLState,resolveWindowURLToken,resolveWindowDocumentURL,setWindowURLLocation,readWindowDocumentURL}=await import('../src/runtime/window-url-state.mjs');
 const doc={},token=createWindowURLState(doc,'https://example.test/a');let calls=0;
 const fake=new Proxy({},{get(){calls++;throw Error('guest');}});
 assert.throws(()=>resolveWindowURLToken(fake),TypeError);assert.throws(()=>setWindowURLLocation(token,fake),TypeError);
 assert.equal(resolveWindowURLToken(token),'https://example.test/a');setWindowURLLocation(token,null);
 assert.equal(readWindowDocumentURL(doc),'https://example.test/a');assert.equal(resolveWindowDocumentURL({}),'about:blank');assert.equal(calls,0);
});
