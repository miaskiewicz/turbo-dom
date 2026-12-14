import {readFileSync,writeFileSync,mkdtempSync,mkdirSync,rmSync} from 'node:fs';
import {join,dirname} from 'node:path';
import {tmpdir} from 'node:os';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {makeDocumentProbe} from '/Users/grzegorz/.codex/worktrees/authored-host-audit/turbo-dom/harness/dom-wpt/nodes-document-worker.mjs';
const root='/private/tmp/turbo-dom-wpt-checkout', name=process.argv[2], path=`dom/nodes/CharacterData-${name}.html`, files=[path,'resources/testharness.js','resources/testharnessreport.js'];
const bytes=Object.fromEntries(files.map(f=>[f,readFileSync(join(root,f))]));
const hex=b=>createHash('sha256').update(b).digest('hex');
if(hex(bytes[files[1]])!=='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa'||hex(bytes[files[2]])!=='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae')throw Error('harness changed');
if(hex(bytes[path])!==process.argv[3])throw Error('fixture changed');
const html=bytes[path].toString(), inline=[...html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)].filter(m=>!m[1].includes('src='));if(inline.length!==1)throw Error('inline changed');
const fixture=inline[0][2],harness=bytes[files[1]].toString();
const method={appendChild:'CharacterData.prototype.appendChild=function(n){return n}',appendData:'CharacterData.prototype.appendData=function(){}',deleteData:'CharacterData.prototype.deleteData=function(){}',insertData:'CharacterData.prototype.insertData=function(){}',replaceData:'CharacterData.prototype.replaceData=function(){}',substringData:'CharacterData.prototype.substringData=function(){return ""}',surrogates:'CharacterData.prototype.substringData=function(){return ""}',data:'Object.defineProperty(CharacterData.prototype,"data",{...Object.getOwnPropertyDescriptor(CharacterData.prototype,"data"),set:function(){}})'};const inject=method[name];if(!inject)throw Error('unknown case');
const dir=mkdtempSync(join(tmpdir(),'wpt-char-audit-'));
try{for(const name of files){mkdirSync(dirname(join(dir,name)),{recursive:true});writeFileSync(join(dir,name),bytes[name]);}
 const results={};for(const broken of [false,true]){const source=broken?html.replace(inline[0][0],`<script>${inject}\n${fixture}</script>`):html;writeFileSync(join(dir,path),source);const hashes=Object.fromEntries(files.map(f=>[f,hex(readFileSync(join(dir,f)))]));let run=spawnSync(process.execPath,['/Users/grzegorz/.codex/worktrees/authored-host-audit/turbo-dom/harness/dom-wpt/worker.mjs',dir,path,JSON.stringify(hashes)],{encoding:'utf8',timeout:15000});if(run.status!==0)throw Error(run.stderr);let npm=JSON.parse(run.stdout);const probe=join(dir,'probe.js');writeFileSync(probe,makeDocumentProbe([harness,...(broken?[inject]:[]),fixture],false));run=spawnSync('/private/tmp/turbo-dom-wpt-target/debug/examples/wpt_document_probe',[probe,join(dir,path)],{encoding:'utf8',timeout:15000});if(run.status!==0)throw Error(run.stderr);let native=JSON.parse(run.stdout);results[broken?'broken':'normal']={npm:{outcome:npm.outcome,rows:npm.results.map(x=>[x.name,x.status])},native:{outcome:native.outcome,rows:native.results.map(x=>[x.name,x.status])}};}
console.log(JSON.stringify({fixture:hex(bytes[path]),harness:hex(bytes[files[1]]),results},null,2));
}finally{rmSync(dir,{recursive:true,force:true})}
