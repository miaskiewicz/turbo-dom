import {test} from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,writeFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {spawnSync} from 'node:child_process';
import {createRequire} from 'node:module';
import {SCRIPT_TREE_NAMED_SOURCE,scriptTreeNativeNamedStage} from './next50-script-tree.mjs';
const fixture='<!doctype html><body><div id=container><div id=target></div></div></body>';
const stage=scriptTreeNativeNamedStage(SCRIPT_TREE_NAMED_SOURCE);
const mutations={
 clean:'',
 own:"Object.defineProperty(window,'target',{value:document.getElementById('target'),configurable:true});",
 duplicate:"const duplicate=document.createElement('p');duplicate.id='target';document.body.appendChild(duplicate);",
 inheritedValue:"Object.defineProperty(Window.prototype,'target',{value:document.getElementById('target'),configurable:true});",
 inherited:"Object.defineProperty(Window.prototype,'target',{get(){return document.getElementById('target')},configurable:true});",
 missing:"document.getElementById('target').remove();",
};
function program(mutation){return `JSON.stringify((()=>{${mutation}try{${stage}return {accepted:true,provider:globalThis.__scriptTreeNamedProvider}}catch(error){return {accepted:false,message:error.message}}})())`;}
const live=`JSON.stringify((()=>{${stage}
 const node=target,containerNode=container;node.id='renamed';const renamed=window.target===undefined;
 containerNode.removeChild(node);const removed=window.renamed===undefined;
 node.id='target';containerNode.appendChild(node);const reinserted=target===node;
 const duplicate=document.createElement('p');duplicate.id='target';document.body.appendChild(duplicate);const collection=window.target;
 const duplicateLive=collection.length===2;node.remove();const collectionLive=collection.length===1&&target===duplicate;
 window.target=17;const assigned=target===17;delete window.target;const restored=target===duplicate;
 return {renamed,removed,reinserted,duplicateLive,collectionLive,assigned,restored};})())`;
function assertControl(name,value){assert.equal(value.accepted,name==='clean',JSON.stringify(value));if(name==='clean')assert.equal(value.provider,'native-window-named-access-v1');else assert.match(value.message,/named global|named prototype/);}
const probe=process.env.WPT_ASYNC_PROBE;
for(const mode of ['chrome-158','spec'])test(`native script-tree names and collision controls in ${mode}`,{skip:!probe},()=>{
 const dir=mkdtempSync(join(tmpdir(),'script-tree-native-'));
 try{
  const html=join(dir,'fixture.html'),js=join(dir,'probe.js');writeFileSync(html,fixture);
  const run=source=>{writeFileSync(js,`(async()=>{globalThis.__wptTakeTask=()=>null;return ${source}})()`);const result=spawnSync(probe,[js,html],{encoding:'utf8',timeout:15000,env:{...process.env,TURBO_DOM_WPT_CONFORMANCE:mode}});assert.equal(result.status,0,result.stderr);return JSON.parse(result.stdout);};
  for(const [name,mutation] of Object.entries(mutations))assertControl(name,run(program(mutation)));
  assert.ok(Object.values(run(live)).every(value=>value===true));
 }finally{rmSync(dir,{recursive:true,force:true});}
});
test('Chrome script-tree names and collision controls',{skip:!process.env.CHROME_BINARY||!process.env.PLAYWRIGHT_MODULE},async()=>{
 const require=createRequire(import.meta.url),{chromium}=require(process.env.PLAYWRIGHT_MODULE);
 const browser=await chromium.launch({executablePath:process.env.CHROME_BINARY,headless:true});
 try{
  const page=await browser.newPage();
  for(const [name,mutation] of Object.entries(mutations)){await page.setContent(fixture);assertControl(name,JSON.parse(await page.evaluate(program(mutation))));await page.goto('about:blank');}
  await page.setContent(fixture);assert.ok(Object.values(JSON.parse(await page.evaluate(live))).every(value=>value===true));
 }finally{await browser.close();}
});
