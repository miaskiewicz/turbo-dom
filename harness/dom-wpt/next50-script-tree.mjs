import {createHash}from'node:crypto';
import {Document} from '../../src/runtime/dom.mjs';
import {eventWindowOwnsDocument} from '../../src/runtime/events.mjs';
export const SCRIPT_TREE_SOURCES=Object.freeze({
"dom/nodes/remove-next-sibling-during-replace-with.html":"a0c64b9ad1d47461a1701ba64e45990f29ce8db67ecae1ac70b914a47cf101d1",
"dom/nodes/remove-unscopable.html":"5391231a675349d5c68a08e825b446752f8eac199621abb56873ec56f3754af8",
});
export const SCRIPT_TREE_HELPERS=Object.freeze({'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa','resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae'});
export function isScriptTreeSource(file,url,bytes){return url==='/'+file&&Boolean(SCRIPT_TREE_SOURCES[file])&&createHash('sha256').update(bytes).digest('hex')===SCRIPT_TREE_SOURCES[file];}
export function scriptTreeResources(file,resources){const expected={[file]:SCRIPT_TREE_SOURCES[file],...SCRIPT_TREE_HELPERS};return Boolean(SCRIPT_TREE_SOURCES[file])&&Object.keys(resources).length===3&&Object.entries(expected).every(([k,v])=>resources[k]===v);}
// Tokens consume complete script bodies, so template-looking JavaScript stays code.
export function scriptTreeProgram(file,source){
 if(!isScriptTreeSource(file,'/'+file,Buffer.from(source)))throw Error('Unreviewed script-tree source');
 const result=[];let depth=0,inert=0;
 for(const match of source.matchAll(/<template\b[^>]*>|<\/template\s*>|<script\b[^>]*>[\s\S]*?<\/script\s*>/gi)){
  const token=match[0];if(/^<template\b/i.test(token)){depth++;continue;}if(/^<\/template/i.test(token)){if(--depth<0)throw Error('Invalid template depth');continue;}
  if(depth){inert++;continue;}const open=token.indexOf('>'),attrs=token.slice(7,open);if(/\bsrc\s*=/i.test(attrs))continue;
  result.push({source:token.slice(open+1,token.lastIndexOf('</')),line:source.slice(0,match.index+open+1).split('\n').length-1});
 }
 if(depth!==0||result.length!==1||inert!==(file.includes('remove-next-')?1:0))throw Error('Unexpected authored program boundaries');
 return result;
}
export const SCRIPT_TREE_NAMED_SOURCE='dom/nodes/remove-next-sibling-during-replace-with.html';
export const SCRIPT_TREE_NPM_NAMED_PROVIDER='runtime-window-live-delegates-v1';
export const SCRIPT_TREE_NATIVE_NAMED_PROVIDER='native-window-named-access-v1';
export const SCRIPT_TREE_NAMED_IDS=Object.freeze(['container','target']);
const namedQuery=Document.prototype.querySelectorAll,namedApply=Reflect.apply,namedGet=Reflect.get,namedSet=Reflect.set,namedOwn=Object.getOwnPropertyDescriptor,namedPrototype=Object.getPrototypeOf,namedDefine=Object.defineProperty;
// The split Node global delegates to genuine Window named access.
export function stageScriptTreeNamedGlobals(file,context,window,document){
 if(file!==SCRIPT_TREE_NAMED_SOURCE)return;
 if(!eventWindowOwnsDocument(window,document))throw Error('Invalid script-tree Window/document pair');
 const prototype=namedPrototype(window);
 for(const name of SCRIPT_TREE_NAMED_IDS){
  const matches=namedApply(namedQuery,document,[`[id="${name}"]`]);
  if(matches.length!==1||name in context||namedOwn(window,name)||prototype&&name in prototype||namedGet(window,name,window)!==matches[0])throw Error('Script-tree named global collision');
 }
 for(const name of SCRIPT_TREE_NAMED_IDS)namedDefine(context,name,{configurable:true,enumerable:true,
  get(){return namedGet(window,name,window);},
  set(value){if(!namedSet(window,name,value,window))throw TypeError('Script-tree named assignment failed');},
 });
 return SCRIPT_TREE_NPM_NAMED_PROVIDER;
}
// Native globals already inherit named access; validate it without replacing it.
export function scriptTreeNativeNamedStage(file){
 if(file!==SCRIPT_TREE_NAMED_SOURCE)return '';
 return `(() => {for(const name of ${JSON.stringify(SCRIPT_TREE_NAMED_IDS)}){
 const matches=Document.prototype.querySelectorAll.call(document,'[id="'+name+'"]');
 if(window!==globalThis||document.defaultView!==window||matches.length!==1||Object.hasOwn(window,name)||window[name]!==matches[0])throw Error('Native script-tree named global collision');
 let owner=Object.getPrototypeOf(window);while(owner!==null){const descriptor=Object.getOwnPropertyDescriptor(owner,name);if(descriptor){if(owner!==Object.getPrototypeOf(Window.prototype)||!('value' in descriptor)||descriptor.value!==matches[0])throw Error('Native script-tree named prototype collision');break;}owner=Object.getPrototypeOf(owner);}
 if(owner===null)throw Error('Native script-tree named provider missing');
 }globalThis.__scriptTreeNamedProvider=${JSON.stringify(SCRIPT_TREE_NATIVE_NAMED_PROVIDER)};})();`;
}
export function scriptTreeStage(file){return `globalThis.__scriptTreeTemplateInert=${file.includes('remove-next-')?"Boolean(document.querySelector('b'))&&!document.querySelector('template').content.querySelector('script').isConnected":"null"};${file.includes('remove-next-')?"if(!__scriptTreeTemplateInert)throw Error('Template script was not inert before fixture');":""}`;}
export const SCRIPT_TREE_LISTENER_PROOF=`(() => {globalThis.__scriptTreeListener=async_test('__script_tree_inline_listener');const div=document.createElement('div');div.setAttribute('onclick',"__scriptTreeListener.step(()=>assert_unreached('__script_tree_inline_listener'))");div.dispatchEvent(new Event('click'));__scriptTreeListener.done();})();`;
export function consumeScriptTreeListener(results){const proofs=results.filter(row=>row.name==='__script_tree_inline_listener');if(proofs.length!==1||proofs[0].status!==1||!proofs[0].message?.includes('__script_tree_inline_listener'))return false;results.splice(results.indexOf(proofs[0]),1);return true;}
export const SCRIPT_TREE_PROOF=`(() => {
 let count=0;globalThis.__scriptTreeCount=()=>count++;
 const script=document.createElement('script');script.textContent='__scriptTreeCount()';document.body.appendChild(script);script.remove();document.body.appendChild(script);script.remove();
 const clone=script.cloneNode(true);document.body.appendChild(clone);clone.remove();
 if(count!==1)throw Error('Inserted script execution state invalid');
 const div=document.createElement('div');document.body.appendChild(div);div.innerHTML='<script>__scriptTreeCount()<\/script>';if(count!==1)throw Error('Fragment script ran');const parsedScript=div.firstChild;document.body.appendChild(parsedScript);parsedScript.remove();if(count!==1)throw Error('Fragment script became active after moving');div.remove();
 globalThis.__scriptTreeHost={model:'document-scoped-inline-execution',once:true,parserFragmentInert:true,templateScriptInitiallyInert:globalThis.__scriptTreeTemplateInert,namedProvider:globalThis.__scriptTreeNamedProvider??null};
})();`;
export function validScriptTreeHost(engine,row){
 if(!['npm','browserEnv'].includes(engine)||!Object.hasOwn(SCRIPT_TREE_SOURCES,row.file))return true;
 const host=row.scriptHost;
 const provider=row.file===SCRIPT_TREE_NAMED_SOURCE?(engine==='npm'?SCRIPT_TREE_NPM_NAMED_PROVIDER:SCRIPT_TREE_NATIVE_NAMED_PROVIDER):null;
 return host?.model==='document-scoped-inline-execution'&&host.namedProvider===provider&&host.once===true&&host.parserFragmentInert===true&&host.templateScriptInitiallyInert===(row.file.includes('remove-next-')?true:null);
}
