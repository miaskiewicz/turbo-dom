import {readFileSync,writeFileSync,mkdtempSync,mkdirSync,rmSync} from 'node:fs';
import {join,dirname} from 'node:path';
import {tmpdir} from 'node:os';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {makeDocumentProbe} from '/Users/grzegorz/.codex/worktrees/authored-host-audit/turbo-dom/harness/dom-wpt/nodes-document-worker.mjs';
const probeBinary='/private/tmp/dom-audit-document-4251e551';if(createHash('sha256').update(readFileSync(probeBinary)).digest('hex')!=='180c1cb72baea0bc614a57adfdfee0924ff271c17f43d003e301e5f7e0c6782e')throw Error('probe changed');
const root='/private/tmp/turbo-dom-wpt-checkout', name=process.argv[2], path=`dom/nodes/${name}.html`, files=[path,'resources/testharness.js','resources/testharnessreport.js'];
const bytes=Object.fromEntries(files.map(f=>[f,readFileSync(join(root,f))]));
const hex=b=>createHash('sha256').update(b).digest('hex');
if(hex(bytes[files[1]])!=='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa'||hex(bytes[files[2]])!=='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae')throw Error('harness changed');
if(hex(bytes[path])!==process.argv[3])throw Error('fixture changed');
const html=bytes[path].toString(), inline=[...html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)].filter(m=>!m[1].includes('src='));if(inline.length!==1)throw Error('inline changed');
const fixture=inline[0][2],harness=bytes[files[1]].toString();
const key=name.startsWith('Node-childNodes')?'childNodes':name==='Node-nodeValue'?'nodeValue':'normalize';const targets=key==='nodeValue'?'[Node.prototype,CharacterData.prototype,Attr.prototype]':'[Node.prototype]';const replacement=key==='normalize'?(process.env.AUDIT_NORMALIZE_NOOP==='1'?'value:function(){}':'value:function(){throw Error("broken normalize")}'):'get:function(){throw Error("broken node getter")}';const inject=`var __auditTargets=${targets};var __auditKey=${JSON.stringify(key)};var __auditOld=__auditTargets.map(p=>Object.getOwnPropertyDescriptor(p,__auditKey));for(const p of __auditTargets)Object.defineProperty(p,__auditKey,{configurable:true,${replacement}})`;const restore='for(let i=0;i<__auditTargets.length;i++){if(__auditOld[i])Object.defineProperty(__auditTargets[i],__auditKey,__auditOld[i]);else delete __auditTargets[i][__auditKey]}';
const dir=mkdtempSync(join(tmpdir(),'wpt-char-audit-'));
try{for(const name of files){mkdirSync(dirname(join(dir,name)),{recursive:true});writeFileSync(join(dir,name),bytes[name]);}
 const results={};for(const broken of [false,true]){const source=broken?html.replace(inline[0][0],`<script${inline[0][1]}>${inject}\ntry {${fixture}\n} finally {${restore}}</script>`):html;writeFileSync(join(dir,path),source);const hashes=Object.fromEntries(files.map(f=>[f,hex(readFileSync(join(dir,f)))]));let run=spawnSync(process.execPath,['/Users/grzegorz/.codex/worktrees/authored-host-audit/turbo-dom/harness/dom-wpt/worker.mjs',dir,path,JSON.stringify(hashes)],{encoding:'utf8',timeout:15000});if(run.status!==0)throw Error(run.stderr);let npm=JSON.parse(run.stdout);const probe=join(dir,'probe.js');writeFileSync(probe,makeDocumentProbe([harness,broken?`${inject}\ntry {${fixture}\n} finally {${restore}}`:fixture],false));run=spawnSync(probeBinary,[probe,join(dir,path)],{encoding:'utf8',timeout:15000});if(run.status!==0)throw Error(run.stderr);let native=JSON.parse(run.stdout);results[broken?'broken':'normal']={npm:{outcome:npm.outcome,complete:npm.complete,rows:npm.results.map(x=>[x.name,x.status])},native:{outcome:native.outcome,complete:native.complete,rows:native.results.map(x=>[x.name,x.status])}};}
console.log(JSON.stringify({fixture:hex(bytes[path]),harness:hex(bytes[files[1]]),results},null,2));
}finally{rmSync(dir,{recursive:true,force:true})}
