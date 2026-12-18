import {test} from 'node:test';
import assert from 'node:assert/strict';
import {Document,MutationObserver} from '../src/runtime/dom.mjs';

test('ChildNode arguments convert to DOMStrings before mutation, as in Chrome 158',()=>{
 const doc=new Document(),p=doc.createElement('p'),c=doc.createComment('x');p.append(c);c.after(null,undefined,12,false);
 assert.deepEqual([...p.childNodes].map(n=>[n.nodeType,n.nodeValue]),[[8,'x'],[3,'null'],[3,'undefined'],[3,'12'],[3,'false']]);
 const detached=doc.createComment('z'),calls=[];detached.after({toString(){calls.push('detached');return 'x'}});assert.deepEqual(calls,['detached']);
 const q=doc.createElement('p'),node=doc.createComment('y');q.append(node);node.after({toString(){calls.push('coerce');node.remove();return 'x'}});assert.deepEqual(calls,['detached','coerce']);assert.equal(q.childNodes.length,0);
 assert.throws(()=>q.append(Symbol('x')),TypeError);
});
test('variadic conversion finishes before moving nodes or changing children',()=>{
 const doc=new Document(),p=doc.createElement('p'),q=doc.createElement('q'),child=doc.createElement('i');p.append(child);q.append('old');
 const bad={toString(){throw Error('conversion')}};assert.throws(()=>q.append(child,bad),/conversion/);assert.equal(child.parentNode,p);assert.equal(q.textContent,'old');
 assert.throws(()=>q.replaceChildren(child,bad),/conversion/);assert.equal(child.parentNode,p);assert.equal(q.textContent,'old');
 const seen=[];q.prepend({toString(){seen.push(1);return 'a'}},{toString(){seen.push(2);return 'b'}});assert.deepEqual(seen,[1,2]);assert.equal(q.textContent,'abold');
});
test('DocumentType and DocumentFragment expose their convenience methods',()=>{
 const doc=new Document(),type=doc.implementation.createDocumentType('html','',''),fragment=doc.createDocumentFragment();
 const calls=[];
 for(const name of ['before','after','replaceWith'])type[name]({toString(){calls.push(name);return name}});
 assert.deepEqual(calls,['before','after','replaceWith']);
 fragment.append('b');fragment.prepend('a');assert.equal(fragment.textContent,'ab');
});

test('coercion can adopt the receiver and duplicate nodes retain their last position',()=>{
 const a=new Document(),b=new Document(),p=a.createElement('p'),q=b.createElement('q'),child=a.createComment('x');p.append(child);
 child.after({toString(){q.append(child);return 'm'}});
 assert.equal(p.childNodes.length,0);assert.deepEqual([...q.childNodes].map(n=>[n.nodeName,n.nodeValue,n.ownerDocument===b]),[['#comment','x',true],['#text','m',true]]);
 const root=a.createElement('r'),x=a.createElement('x'),y=a.createElement('y'),z=a.createElement('z');root.append(x,y,z);
 const observer=new MutationObserver(()=>{});observer.observe(root,{childList:true});x.after(z,z,y);
 assert.deepEqual([...root.children].map(n=>n.localName),['x','z','y']);
 assert.deepEqual(observer.takeRecords().map(row=>[[...row.addedNodes].map(n=>n.localName),[...row.removedNodes].map(n=>n.localName)]),[[[],['z']],[[],['y']],[['z','y'],[]]]);
});

test('coercion happens once before custom-element reaction scope',async()=>{
 const {createEnvironment}=await import('../src/runtime/index.mjs');const {document,window}=createEnvironment('<body><main></main></body>');
 const calls=[];window.customElements.define('x-tree-probe',class extends window.HTMLElement{connectedCallback(){calls.push('connected')}});
 const node=document.createElement('x-tree-probe'),parent=document.querySelector('main');
 parent.prepend(node,{toString(){calls.push('coerce');return '!'}});
 assert.deepEqual(calls,['coerce','connected']);assert.equal(parent.textContent,'!');assert.equal(parent.firstChild,node);
});

test('all ChildNode convenience methods convert detached arguments',()=>{
 const doc=new Document(),child=doc.createTextNode('x'),calls=[];
 for(const name of ['before','after','replaceWith'])child[name]({[Symbol.toPrimitive](hint){calls.push([name,hint]);return 'x'}});
 assert.deepEqual(calls,[['before','string'],['after','string'],['replaceWith','string']]);
 assert.throws(()=>child.after(Symbol()),TypeError);
});
test('duplicate fragment children retain last occurrence and observer order',()=>{
 const doc=new Document(),root=doc.createElement('r'),a=doc.createElement('a'),b=doc.createElement('b'),frag=doc.createDocumentFragment();
 frag.append(a,b);const observer=new MutationObserver(()=>{});observer.observe(root,{childList:true});
 root.append(frag,a);assert.deepEqual([...root.children].map(node=>node.localName),['b','a']);
 assert.deepEqual([...observer.takeRecords()[0].addedNodes].map(node=>node.localName),['b','a']);
});
test('connected custom-element reactions follow converted ChildNode operations',async()=>{
 const {createEnvironment}=await import('../src/runtime/index.mjs');const {document,window}=createEnvironment('<body><main></main></body>');
 const events=[];window.customElements.define('x-child-convert',class extends window.HTMLElement{connectedCallback(){events.push('connected')} disconnectedCallback(){events.push('disconnected')}});
 const parent=document.querySelector('main'),node=document.createElement('x-child-convert');parent.append(node);events.length=0;
 let calls=0;node.before({toString(){calls++;return 'before'}});node.after({toString(){calls++;return 'after'}});
 assert.equal(calls,2);assert.equal(parent.textContent,'beforeafter');assert.deepEqual(events,[]);
 node.replaceWith({toString(){calls++;return 'replacement'}});assert.equal(calls,3);assert.equal(parent.textContent,'beforereplacementafter');assert.deepEqual(events,['disconnected']);
 parent.replaceChildren({toString(){calls++;return 'end'}});assert.equal(calls,4);assert.equal(parent.textContent,'end');
});

test('outerHTML preserves document and fragment parent rules',async()=>{
 const {createEnvironment}=await import('../src/runtime/index.mjs');const {document}=createEnvironment('<html><body></body></html>');
 assert.throws(()=>{document.documentElement.outerHTML='<html></html>'},{name:'NoModificationAllowedError'});
 const frag=document.createDocumentFragment(),el=document.createElement('i');frag.append(el);el.outerHTML='<b>ok</b>';assert.equal(frag.firstChild.localName,'b');assert.equal(frag.textContent,'ok');
});
test('outerHTML replacement delivers custom-element reactions',async()=>{
 const {createEnvironment}=await import('../src/runtime/index.mjs');const {document,window}=createEnvironment('<body><main></main></body>');
 const events=[];window.customElements.define('x-tree-outer',class extends window.HTMLElement{connectedCallback(){events.push('connected')} disconnectedCallback(){events.push('disconnected')}});
 const parent=document.querySelector('main'),old=document.createElement('x-tree-outer');parent.append(old);events.length=0;old.outerHTML='<span>new</span>';
 assert.deepEqual(events,['disconnected']);assert.equal(parent.textContent,'new');
});
