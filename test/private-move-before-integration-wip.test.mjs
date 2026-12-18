import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';
import {createWindow} from '../src/runtime/window.mjs';
import {readPrivateTreeParent} from '../src/runtime/dom.mjs';
test('moveBefore uses private links when public ancestry and child methods are shadowed',()=>{
 const {document}=createEnvironment('<body><div><i></i></div><section><b></b></section></body>');
 const old=document.body.firstElementChild,next=old.nextElementSibling,node=old.firstElementChild,reference=next.firstElementChild;let calls=0;
 for(const target of [old,next,node,reference])for(const field of ['parentNode','ownerDocument','__children','getRootNode'])Object.defineProperty(target,field,{get(){calls++;throw Error(field);}});
 next.moveBefore(node,reference);
 assert.equal(readPrivateTreeParent(node),next);assert.equal(next.firstChild,node);assert.equal(node.nextSibling,reference);assert.equal(old.childNodes.length,0);assert.equal(calls,0);
});
test('moveBefore leaves source linked when lazy base URL conversion throws',()=>{
 const {document,window}=createEnvironment('<head><base href="/old/"></head><body></body>',{url:'https://old.test/a'});
 const node=document.head.firstElementChild,head=document.head,body=document.body,error=Error('conversion'),observer=new window.MutationObserver(()=>{});observer.observe(head,{childList:true});
 createWindow(document,{url:{toString(){assert.equal(readPrivateTreeParent(node),head);throw error;}}});
 assert.throws(()=>body.moveBefore(node,null),caught=>caught===error);assert.equal(readPrivateTreeParent(node),head);assert.equal(body.childNodes.length,0);assert.equal(observer.takeRecords().length,0);
});
