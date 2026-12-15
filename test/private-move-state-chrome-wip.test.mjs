import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {runInNewContext} from 'node:vm';
import {createEnvironment} from '../src/runtime/index.mjs';
test('atomic moves use private control state and match pinned Opaque lifecycle',()=>{
 const fixture=JSON.parse(readFileSync(new URL('./fixtures/private-move-state-chrome158-v1.json',import.meta.url)));
 const source=readFileSync(new URL('../scripts/private-move-state-probe.js',import.meta.url),'utf8');
 assert.equal(createHash('sha256').update(source).digest('hex'),fixture.probeSha256);
 const {document}=createEnvironment();const result=runInNewContext(source,{document});
 assert.deepEqual(JSON.parse(JSON.stringify(result)),fixture.result);
});
test('option move selectedness uses private groups and skips own methods',()=>{
 const {document}=createEnvironment('<body><select id="a"><optgroup disabled><option id="d">disabled</option></optgroup><option id="first">first</option><option>last</option></select><select id="b"><option selected>old</option></select></body>');
 const left=document.getElementById('a'),right=document.getElementById('b'),option=document.getElementById('first'),old=right.firstElementChild;let calls=0;
 for(const target of [left,right,option])for(const key of ['getElementsByTagName','hasAttribute','multiple','ownerDocument','parentNode'])Object.defineProperty(target,key,{get(){calls++;throw Error(key);},configurable:true});
 right.moveBefore(option,null);
 for(const target of [left,right,option])for(const key of ['getElementsByTagName','hasAttribute','multiple','ownerDocument','parentNode'])delete target[key];
 assert.equal(option.selected,true);assert.equal(old.selected,false);assert.equal(left.selectedIndex,1);assert.equal(calls,0);
 const root=document.createElement('div'),a=document.createElement('section'),b=document.createElement('section'),loose=document.createElement('option');root.append(a,b);a.append(loose);loose.selected=true;b.moveBefore(loose,null);assert.equal(loose.selected,true);
});
test('radio move grouping uses private form IDs, names and type fields',()=>{
 const {document}=createEnvironment('<body><form id="a"></form><form id="b"></form><div id="left"></div><div id="right"></div></body>');
 const left=document.getElementById('left'),right=document.getElementById('right'),node=document.createElement('input'),other=document.createElement('input');
 for(const input of [node,other]){input.type='radio';input.name='group';input.setAttribute('form','a');}left.append(node);right.append(other);other.checked=true;node.checked=true;
 let calls=0;for(const input of [node,other])for(const key of ['form','type','name','checked','__radioGroup'])Object.defineProperty(input,key,{get(){calls++;throw Error(key);},configurable:true});
 right.moveBefore(node,null);
 for(const input of [node,other])for(const key of ['form','type','name','checked','__radioGroup'])delete input[key];
 assert.equal(node.checked,true);assert.equal(other.checked,false);assert.equal(calls,0);
 node.setAttribute('form','');node.checked=true;other.checked=true;assert.equal(node.checked,true);assert.equal(other.checked,true);
});
test('native option moves do not write author selection-cache accessors or flags',()=>{
 for(const mode of ['fixed-data','readonly-data','getter']){
  const {document}=createEnvironment('<body><select><option selected>move</option></select><select></select></body>');
  const left=document.body.firstElementChild,right=left.nextElementSibling,option=left.firstElementChild;let calls=0;
  Object.defineProperty(right,'__autoSelected',mode==='getter'?{get(){calls++;throw Error('cache');},configurable:false}:{value:undefined,writable:mode==='fixed-data',configurable:false});
  right.moveBefore(option,null);assert.equal(option.parentNode,right);assert.equal(calls,0);assert.equal(Object.getOwnPropertyDescriptor(right,'__autoSelected').configurable,false);
 }
});
test('private radio grouping handles missing and blocked explicit form IDs',()=>{
 const {document}=createEnvironment('<body><div id="f"></div><form id="f"></form><section><input type="radio" name="g" form="missing" checked><input type="radio" name="g" form="missing"></section></body>');
 const inputs=document.querySelectorAll('input'),a=inputs[0],b=inputs[1];b.checked=true;assert.equal(a.checked,false);
 a.setAttribute('form','f');a.checked=true;assert.equal(b.checked,false);
 document.body.firstElementChild.remove();b.checked=true;assert.equal(a.checked,true);assert.equal(b.checked,true);
 a.removeAttribute('name');a.checked=true;assert.equal(b.checked,true);
});
test('private option moves preserve multiple selectedness and disabled defaults',()=>{
 const {document}=createEnvironment('<body><select multiple><option selected>a</option><option selected>b</option></select><select multiple><option selected>old</option></select><select><option disabled>d</option><option>first</option></select><select></select></body>');
 const selects=document.querySelectorAll('select'),a=selects[0].firstElementChild,old=selects[1].firstElementChild;
 selects[1].moveBefore(a,null);assert.equal(a.selected,true);assert.equal(old.selected,true);assert.equal(selects[0].firstElementChild.selected,true);
 const disabled=selects[2].firstElementChild;selects[3].moveBefore(disabled,null);assert.equal(disabled.selected,false);
});
test('radio state changes reject corrupted private ancestry instead of looping',async()=>{
 const {Document}=await import('../src/runtime/dom.mjs');
 const {document:source}=createEnvironment('<body><input type="radio" name="g"></body>'),soa=source.__buf.soa;
 const inputIndex=source.querySelector('input').__idx,oldFirst=soa.firstChild[inputIndex],oldParent=soa.parent[inputIndex],target=new Document();
 try{soa.firstChild[inputIndex]=inputIndex;soa.parent[inputIndex]=inputIndex;target.__load(soa);}finally{soa.firstChild[inputIndex]=oldFirst;soa.parent[inputIndex]=oldParent;}
 const input=target.__nodeAt(inputIndex);input.__children();
 assert.throws(()=>{input.checked=true;},/Invalid cyclic ancestry/);
});
