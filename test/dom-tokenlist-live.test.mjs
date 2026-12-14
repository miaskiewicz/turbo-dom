import {test} from 'node:test';
import assert from 'node:assert/strict';
import {Document} from '../src/runtime/dom.mjs';

test('classList exposes live indexed ordered tokens as in Chrome 158',()=>{
 const doc=new Document(),el=doc.createElement('span');el.setAttribute('class',' a\ta  b\u00a0c ');const list=el.classList;
 assert.equal(list,el.classList);assert.equal(list.value,' a\ta  b\u00a0c ');assert.deepEqual([...list],['a','b\u00a0c']);assert.deepEqual(Object.keys(list),['0','1']);
 assert.deepEqual(Object.getOwnPropertyDescriptor(list,'0'),{value:'a',writable:false,enumerable:true,configurable:true});
 for(const name of ['keys','values','entries','forEach'])assert.equal(list[name],Array.prototype[name]);assert.equal(list[Symbol.iterator],Array.prototype.values);
 const iter=list.values();assert.deepEqual(iter.next(),{value:'a',done:false});el.setAttribute('class','x y z');assert.deepEqual(iter.next(),{value:'y',done:false});assert.deepEqual(iter.next(),{value:'z',done:false});assert.equal(iter.next().done,true);
 const seen=[];list.forEach((value,index)=>{seen.push([value,index]);if(!index)el.setAttribute('class','m')});assert.deepEqual(seen,[['x',0]]);
});
test('classList indexed reads resist page overrides and Proxy invariant failures',()=>{
 const doc=new Document(),el=doc.createElement('span');el.setAttribute('class','a b');const list=el.classList;
 Object.defineProperty(list,'__list',{value(){throw Error('page')}});Object.defineProperty(el,'getAttributeNS',{value(){throw Error('page')}});
 assert.equal(list[0],'a');assert.equal(0 in list,true);assert.equal(Reflect.set(list,'0','x'),true);assert.equal(Reflect.deleteProperty(list,'0'),false);assert.equal(Reflect.preventExtensions(list),false);assert.equal(Reflect.defineProperty(list,'0',{value:'x',configurable:false}),false);assert.deepEqual([...list],['a','b']);
});

test('classList writes ignore overridden instance methods',()=>{
 const el=new Document().createElement('span');el.setAttribute('class','a');const list=el.classList,proto=Object.getPrototypeOf(list);
 for(const name of ['__set','contains','add','remove'])Object.defineProperty(list,name,{value(){throw Error('page')}});
 Reflect.apply(proto.add,list,['b']);assert.equal(el.getAttribute('class'),'a b');
 assert.equal(Reflect.apply(proto.toggle,list,['a']),false);assert.equal(el.getAttribute('class'),'b');
 assert.equal(Reflect.apply(proto.replace,list,['b','c']),true);assert.equal(el.getAttribute('class'),'c');
 Reflect.apply(proto.remove,list,['c']);assert.equal(el.getAttribute('class'),'');
});

test('classList preserves ordinary expando descriptors and assignments',()=>{
 const list=new Document().createElement('span').classList, token={};
 list.extra=token;
 assert.equal(list.extra,token);
 assert.deepEqual(Object.getOwnPropertyDescriptor(list,'extra'),{value:token,writable:true,enumerable:true,configurable:true});
 list.extra='updated';
 assert.equal(list.extra,'updated');
 assert.equal(delete list.extra,true);
 assert.equal(Object.getOwnPropertyDescriptor(list,'extra'),undefined);
});

test('legacy classList helpers keep token state in sync',()=>{
 const element=new Document().createElement('span'),list=element.classList;
 element.setAttribute('class','one two');
 assert.deepEqual(list.__list(),['one','two']);
 list.__set(['three','four']);
 assert.equal(element.getAttribute('class'),'three four');
 assert.deepEqual([...list],['three','four']);
});
