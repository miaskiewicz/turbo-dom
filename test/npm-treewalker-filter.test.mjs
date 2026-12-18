import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createEnvironment} from '../src/runtime/index.mjs';

test('TreeWalker filter conversion, masks and reentry match Chrome',()=>{
 const expected=JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-treewalker-filter/treewalker-filter-chrome.json',import.meta.url),'utf8')).result;
 const {document,window}=createEnvironment(),root=document.createElement('div');root.innerHTML='<i></i><b></b>';const results=[];
 for(const value of [true,false,0,1,2,3,4,1.9,-65535,65537,Infinity,NaN,null]){const w=document.createTreeWalker(root,0xffffffff,()=>value);results.push([String(value),w.firstChild()?.localName??null])}
 const doc=document.implementation.createHTMLDocument(),documentType=document.createTreeWalker(doc,window.NodeFilter.SHOW_ELEMENT).firstChild().nodeName;
 let walker,recursive,again;walker=document.createTreeWalker(root,0xffffffff,()=>{try{walker.firstChild()}catch(e){recursive=e.name}return 1});walker.firstChild();walker.currentNode=root;again=walker.firstChild().localName;
 let big;try{document.createTreeWalker(root,0xffffffff,()=>1n).firstChild()}catch(e){big=e.name}
 let throwing=true,object={get acceptNode(){if(throwing)throw Error('getter');return function(){return {valueOf(){return 65537}}}}},objectWalker=document.createTreeWalker(root,0xffffffff,object),getterError;try{objectWalker.firstChild()}catch(e){getterError=e.message}throwing=false;const afterGetter=objectWalker.firstChild()?.localName;let functionReceiver,objectReceiver,fn=function(){'use strict';functionReceiver=this;return 1},obj={acceptNode(){'use strict';objectReceiver=this;return 1}};document.createTreeWalker(root,0xffffffff,fn).firstChild();document.createTreeWalker(root,0xffffffff,obj).firstChild();const receivers=[functionReceiver===undefined,objectReceiver===obj];let noncallable;try{document.createTreeWalker(root,0xffffffff,{acceptNode:1}).firstChild()}catch(e){noncallable=e.name}const descriptor=Object.getOwnPropertyDescriptor(window.TreeWalker.prototype,'filter');
 assert.deepEqual({results,documentType,recursive,again,big,getterError,afterGetter,receivers,noncallable,descriptor:[typeof descriptor.get,descriptor.set===undefined,descriptor.enumerable,descriptor.configurable]},expected);
});
