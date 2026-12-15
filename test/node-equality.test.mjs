import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';
const probe=readFileSync(new URL('../scripts/node-equality-probe.js',import.meta.url),'utf8');
for(const mode of ['chrome-158','spec']){
 test(`Node equality and insertion match Chrome in ${mode}`,()=>{
  const control=JSON.parse(readFileSync(new URL('./fixtures/node-equality-chrome158.json',import.meta.url),'utf8'));
  assert.equal(createHash('sha256').update(probe).digest('hex'),control.probeSha256);
  const env=createEnvironment(undefined,{domConformance:mode});
  try{assert.deepEqual(new Function('globalThis',`return ${probe}`)(env.window),control.result);}finally{env.reset();}
 });
 test(`Node equality tracks live private data and attributes in ${mode}`,()=>{
  const env=createEnvironment(undefined,{domConformance:mode});
  try{
   const d=env.document, a=d.createElement('x'), b=d.createElement('x');
   a.setAttributeNS('urn:a','p:x','1');b.setAttributeNS('urn:a','q:x','1');assert.equal(a.isEqualNode(b),true);
   b.getAttributeNodeNS('urn:a','x').value='2';assert.equal(a.isEqualNode(b),false);a.getAttributeNodeNS('urn:a','x').value='2';assert.equal(a.isEqualNode(b),true);
   const text=d.createTextNode('a'),copy=d.createTextNode('a');
   for(const [method,args]of [['appendData',['b']],['insertData',[1,'x']],['deleteData',[1,1]],['replaceData',[0,1,'c']]]){text[method](...args);copy[method](...args);assert.equal(text.isEqualNode(copy),true);}
   for(const key of ['data','nodeValue','textContent']){text[key]='fresh';copy[key]='fresh';assert.equal(text.isEqualNode(copy),true);}
   delete text._data;text.data='deleted';copy.data='deleted';assert.equal(text.isEqualNode(copy),true);
   Object.defineProperty(text,'_data',{value:'diagnostic',writable:false,configurable:true});text.data='changed';copy.data='changed';assert.equal(text.isEqualNode(copy),true);
   assert.equal(text.cloneNode().isEqualNode(copy),true);
   const pi=d.createProcessingInstruction('x','a="1"');pi.setAttribute('b','2');assert.equal(pi.isEqualNode(d.createProcessingInstruction('x',pi.data)),true);pi.data='a="3"';assert.equal(pi.getAttribute('a'),'3');assert.equal(pi.cloneNode().isEqualNode(pi),true);
   const xml=new env.window.DOMParser().parseFromString('<p:x xmlns:p="urn:x"/>','application/xml');assert.equal(xml.documentElement.isEqualNode(d.createElementNS('urn:x','p:x')),false);const clone=xml.documentElement.cloneNode();assert.equal(xml.documentElement.isEqualNode(clone),true);
   const attr=d.createAttribute('a');assert.equal(attr.isEqualNode(d.createAttribute('b')),false);attr.value='x';assert.equal(attr.isEqualNode(d.createAttribute('a')),false);
   const fake=new Proxy({},{get(){throw Error('guest');}});assert.throws(()=>a.isEqualNode(fake),TypeError);assert.throws(()=>env.window.Node.prototype.isEqualNode.call(fake,a),TypeError);
  }finally{env.reset();}
 });
}
test('Node equality walks deep descendants without a JS recursion stack',()=>{
 const env=createEnvironment();try{
  const d=env.document,a=d.createElement('a'),b=d.createElement('a');let x=a,y=b;
  for(let i=0;i<1500;i++){const n=d.createElement('a'),m=d.createElement('a');x.appendChild(n);y.appendChild(m);x=n;y=m;}
  assert.equal(a.isEqualNode(b),true);y.appendChild(d.createTextNode('x'));assert.equal(a.isEqualNode(b),false);
 }finally{env.reset();}
});
