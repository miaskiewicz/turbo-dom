import {readFileSync,writeFileSync,mkdtempSync,mkdirSync,rmSync} from 'node:fs';
import {join,dirname} from 'node:path';
import {tmpdir} from 'node:os';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {makeDocumentProbe} from '/Users/grzegorz/.codex/worktrees/authored-host-audit/turbo-dom/harness/dom-wpt/nodes-document-worker.mjs';
const root='/private/tmp/turbo-dom-wpt-checkout', name=process.argv[2], suffix=process.argv[3], path=`dom/nodes/${name}-getElementsByTagName${suffix}.html`, helper=`dom/nodes/Document-Element-getElementsByTagName${suffix}.js`, files=[path,'resources/testharness.js','resources/testharnessreport.js',helper];
const bytes=Object.fromEntries(files.map(f=>[f,readFileSync(join(root,f))]));
const hex=b=>createHash('sha256').update(b).digest('hex');
if(hex(bytes[files[1]])!=='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa'||hex(bytes[files[2]])!=='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae')throw Error('harness changed');
if(hex(bytes[path])!==process.argv[4])throw Error('fixture changed');const helperHash=suffix==='NS'?'5623dfaaf1753be733801fcb7ae50e5c0a296251c3e54b23b842bc9706fc9894':'bcf19a14d16b659f5aeedd55186c55f96229b6b89f7481160181da2c9dfe7f86';if(hex(bytes[helper])!==helperHash)throw Error('helper changed');
const html=bytes[path].toString(), inline=[...html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)].filter(m=>!m[1].includes('src='));if(inline.length!==1)throw Error('inline changed');
const fixture=inline[0][2],harness=bytes[files[1]].toString();
const method='getElementsByTagName'+suffix;const inject=`var __auditTargets=[Document.prototype,Element.prototype];var __auditMethod=${JSON.stringify(method)};var __auditSaved=__auditTargets.map(p=>p[__auditMethod]);for(const p of __auditTargets)p[__auditMethod]=function(){throw Error("broken tag query")}`;const restore='for(let i=0;i<__auditTargets.length;i++)__auditTargets[i][__auditMethod]=__auditSaved[i]';
const dir=mkdtempSync(join(tmpdir(),'wpt-char-audit-'));
try{for(const name of files){mkdirSync(dirname(join(dir,name)),{recursive:true});writeFileSync(join(dir,name),bytes[name]);}
 const results={};for(const broken of [false,true]){const source=broken?html.replace(inline[0][0],`<script${inline[0][1]}>${inject}\ntry {${fixture}\n} finally {${restore}}</script>`):html;writeFileSync(join(dir,path),source);const hashes=Object.fromEntries(files.map(f=>[f,hex(readFileSync(join(dir,f)))]));let run=spawnSync(process.execPath,['/Users/grzegorz/.codex/worktrees/authored-host-audit/turbo-dom/harness/dom-wpt/worker.mjs',dir,path,JSON.stringify(hashes)],{encoding:'utf8',timeout:15000});if(run.status!==0)throw Error(run.stderr);let npm=JSON.parse(run.stdout);const probe=join(dir,'probe.js');writeFileSync(probe,makeDocumentProbe([harness,bytes[helper].toString(),broken?`${inject}\ntry {${fixture}\n} finally {${restore}}`:fixture],false));run=spawnSync('/private/tmp/turbo-dom-wpt-target/debug/examples/wpt_document_probe',[probe,join(dir,path)],{encoding:'utf8',timeout:15000});if(run.status!==0)throw Error(run.stderr);let native=JSON.parse(run.stdout);results[broken?'broken':'normal']={npm:{outcome:npm.outcome,rows:npm.results.map(x=>[x.name,x.status])},native:{outcome:native.outcome,rows:native.results.map(x=>[x.name,x.status])}};}
console.log(JSON.stringify({fixture:hex(bytes[path]),harness:hex(bytes[files[1]]),results},null,2));
}finally{rmSync(dir,{recursive:true,force:true})}
