import test from 'node:test';
import assert from 'node:assert/strict';
import {parseDocument, HTMLDocument, Event} from '../src/runtime/index.mjs';

test('standalone parseDocument keeps slot reflection and shadow options without a Window',()=>{
 const document=parseDocument('<body><div id="host"><span>light</span></div></body>');
 const host=document.getElementById('host'),child=host.firstElementChild;
 assert.equal(document.defaultView,null);
 assert.equal(document.customElementRegistry,null);
 assert.equal(host.customElementRegistry,null);
 assert.equal(child.slot,'');
 child.slot='named';
 assert.equal(child.getAttribute('slot'),'named');
 const root=host.attachShadow({mode:'open',serializable:true,slotAssignment:'named'});
 assert.equal(root.serializable,true);
 assert.equal(root.slotAssignment,'named');
 assert.equal(root.customElementRegistry,null);
 root.innerHTML='<slot name="named"></slot>';
 assert.equal(child.assignedSlot,root.firstElementChild);
 assert.deepEqual(Array.from(root.firstElementChild.assignedNodes()),[child]);
 child.slot='other';
 assert.equal(child.assignedSlot,null);
 const other=document.createElement('section').attachShadow({mode:'closed',slotAssignment:'manual'});
 assert.equal(other.serializable,false);
 assert.equal(other.slotAssignment,'manual');
});

test('standalone shadow slotchange handler replaces, clears and receives events',()=>{
 const document=parseDocument('<body><div></div></body>');
 const root=document.querySelector('div').attachShadow({mode:'open'});
 const calls=[];
 assert.equal(root.onslotchange,null);
 const first=()=>calls.push('first'),second=function(event){calls.push([this===root,event.type]);};
 root.onslotchange=first;
 assert.equal(root.onslotchange,first);
 root.dispatchEvent(new Event('slotchange'));
 root.onslotchange=second;
 root.dispatchEvent(new Event('slotchange'));
 root.onslotchange={};
 assert.equal(root.onslotchange,null);
 root.dispatchEvent(new Event('slotchange'));
 assert.deepEqual(calls,['first',[true,'slotchange']]);
});

test('exported HTMLDocument interface rejects direct construction',()=>{
 assert.throws(()=>new HTMLDocument(),TypeError);
 const document=parseDocument('<!doctype html><p>text</p>');
 assert.equal(document.nodeType,9);
 assert.equal(document.nodeName,'#document');
});
