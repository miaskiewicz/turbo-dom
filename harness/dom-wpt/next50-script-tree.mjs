import {createHash}from'node:crypto';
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
export function scriptTreeStage(file){return `for(const name of ['container','target']){const node=document.getElementById(name);if(node)Object.defineProperty(globalThis,name,{get:()=>document.getElementById(name),configurable:true});}globalThis.__scriptTreeTemplateInert=${file.includes('remove-next-')?"Boolean(document.querySelector('b'))&&!document.querySelector('template').content.querySelector('script').isConnected":"null"};${file.includes('remove-next-')?"if(!__scriptTreeTemplateInert)throw Error('Template script was not inert before fixture');":""}`;}
export const SCRIPT_TREE_LISTENER_PROOF=`(() => {globalThis.__scriptTreeListener=async_test('__script_tree_inline_listener');const div=document.createElement('div');div.setAttribute('onclick',"__scriptTreeListener.step(()=>assert_unreached('__script_tree_inline_listener'))");div.dispatchEvent(new Event('click'));__scriptTreeListener.done();})();`;
export function consumeScriptTreeListener(results){const proofs=results.filter(row=>row.name==='__script_tree_inline_listener');if(proofs.length!==1||proofs[0].status!==1||!proofs[0].message?.includes('__script_tree_inline_listener'))return false;results.splice(results.indexOf(proofs[0]),1);return true;}
export const SCRIPT_TREE_PROOF=`(() => {
 let count=0;globalThis.__scriptTreeCount=()=>count++;
 const script=document.createElement('script');script.textContent='__scriptTreeCount()';document.body.appendChild(script);script.remove();document.body.appendChild(script);script.remove();
 const clone=script.cloneNode(true);document.body.appendChild(clone);clone.remove();
 if(count!==1)throw Error('Inserted script execution state invalid');
 const div=document.createElement('div');document.body.appendChild(div);div.innerHTML='<script>__scriptTreeCount()<\/script>';if(count!==1)throw Error('Fragment script ran');const parsedScript=div.firstChild;document.body.appendChild(parsedScript);parsedScript.remove();if(count!==1)throw Error('Fragment script became active after moving');div.remove();
 globalThis.__scriptTreeHost={model:'document-scoped-inline-execution',once:true,parserFragmentInert:true,templateScriptInitiallyInert:globalThis.__scriptTreeTemplateInert};
})();`;
export function validScriptTreeHost(engine,row){
 if(!['npm','browserEnv'].includes(engine)||!Object.hasOwn(SCRIPT_TREE_SOURCES,row.file))return true;
 const host=row.scriptHost;
 return host?.model==='document-scoped-inline-execution'&&host.once===true&&host.parserFragmentInert===true&&host.templateScriptInitiallyInert===(row.file.includes('remove-next-')?true:null);
}
