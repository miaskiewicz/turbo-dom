import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';
const probe=readFileSync(new URL('../scripts/treewalker-traversal-probe.js',import.meta.url),'utf8');
for(const mode of ['chrome-158','spec']){
 test(`TreeWalker live traversal matches Chrome in ${mode}`,()=>{
  const control=JSON.parse(readFileSync(new URL('./fixtures/treewalker-traversal-chrome158.json',import.meta.url),'utf8'));
  assert.equal(createHash('sha256').update(probe).digest('hex'),control.probeSha256);
  const env=createEnvironment(undefined,{domConformance:mode});
  try{assert.deepEqual(new Function('globalThis',`return ${probe}`)(env.window),control.result);}finally{env.reset();}
 });
 test(`TreeWalker uses genuine kind and private walker state in ${mode}`,()=>{
  const env=createEnvironment(undefined,{domConformance:mode});
  try{
   const d=env.document,root=d.createDocumentFragment();
   assert.throws(()=>env.window.Document.prototype.createTreeWalker.call({},root),TypeError);
   const elements=[d.createElement('a'),d.createAttribute('a'),d.createTextNode('t'),d.createComment('c'),d.createProcessingInstruction('x',''),d.implementation.createDocumentType('x','',''),d.implementation.createDocument(null,'x').createCDATASection('c')];
   for(const node of [...elements,d,root]){
    const walker=d.createTreeWalker(node,0);
    Object.defineProperty(walker,'root',{get(){throw Error('guest root');}});
    assert.equal(walker.parentNode(),null);
    assert.equal(walker.nextSibling(),null);
    assert.equal(walker.previousSibling(),null);
    assert.throws(()=>{walker.currentNode={};},TypeError);
   }
   for(const node of [elements[0],elements[2],elements[3],elements[4],elements[6]])root.appendChild(node);
   for(const node of [elements[1],elements[5]]){
    const walker=d.createTreeWalker(root,0xffffffff);walker.currentNode=node;
    assert.equal(walker.nextNode(),null);assert.equal(walker.previousNode(),null);
   }
   const skipped=d.createElement('div');skipped.innerHTML='<a><b></b></a><c></c>';
   const climb=d.createTreeWalker(skipped,1,n=>n.localName==='a'?3:n.localName==='b'?2:1);
   assert.equal(climb.firstChild(),skipped.lastChild);
   const foreign=d.implementation.createDocument(null,'root');
   const type=d.implementation.createDocumentType('root','','');foreign.insertBefore(type,foreign.documentElement);
   const all=d.createTreeWalker(foreign,0xffffffff);assert.equal(all.nextNode(),type);
   all.currentNode=foreign.documentElement;assert.equal(all.parentNode(),foreign);
   const fragment=d.createDocumentFragment(), child=d.createElement('x');fragment.appendChild(child);
   const parents=d.createTreeWalker(root,0xffffffff);parents.currentNode=child;assert.equal(parents.parentNode(),fragment);
   const calls=[];const walker=d.createTreeWalker(root,0xffffffff,n=>{calls.push(n);return 1;});
   for(const node of root.childNodes)Object.defineProperty(node,'nodeType',{get(){throw Error('guest kind');}});
   let next;while((next=walker.nextNode()))assert.ok(calls.includes(next));assert.equal(calls.length,5);
   const show=d.createTreeWalker(root,0);assert.equal(show.nextNode(),null);
   assert.throws(()=>Object.getOwnPropertyDescriptor(env.window.TreeWalker.prototype,'currentNode').set.call({},root),TypeError);
   for(const name of ['nextNode','previousNode','firstChild','lastChild','parentNode','nextSibling','previousSibling','detach'])assert.throws(()=>env.window.TreeWalker.prototype[name].call({}),TypeError);
  }finally{env.reset();}
 });
}
