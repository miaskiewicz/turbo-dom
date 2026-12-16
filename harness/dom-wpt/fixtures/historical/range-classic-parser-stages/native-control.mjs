import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { nativeClassicPlan } from '../../../../harness/dom-wpt/ranges-classic-worker.mjs';
const root=process.env.WPT_CHECKOUT, old=process.env.WPT_OLD_CLASSIC_PROBE, candidate=process.env.WPT_CLASSIC_PROBE;
if(!root||!old||!candidate)throw Error('set WPT_CHECKOUT, WPT_OLD_CLASSIC_PROBE and WPT_CLASSIC_PROBE');
const sha=bytes=>createHash('sha256').update(bytes).digest('hex'),file='dom/ranges/Range-set.html';
const snap=`Array.from(document.body.childNodes,n=>[n.nodeName,n.nodeType===3?n.data:null])`;
function run(binary,flag){const plan=nativeClassicPlan(root,file);plan.scripts[0]=`globalThis.__first=${snap};\n`+plan.scripts[0];plan.scripts[1]=`globalThis.__common=${snap};\n`+plan.scripts[1];plan.scripts[plan.scripts.length-1]=`test(()=>{},JSON.stringify([__first,__common]));`;const dir=mkdtempSync(join(tmpdir(),'range-stages-evidence-'));try{const scripts=join(dir,'scripts.json'),html=join(dir,'fixture.html');writeFileSync(scripts,JSON.stringify(plan.scripts));writeFileSync(html,plan.html);const result=spawnSync(binary,[scripts,html,flag],{encoding:'utf8',timeout:15000});if(result.status!==0)throw Error(result.stderr);const data=JSON.parse(result.stdout);if(data.complete?.status!==0||data.results.length!==1)throw Error('native boundary control failed');return {resources:plan.resources,model:data.classicParserTail,boundaries:JSON.parse(data.results[0].name)};}finally{rmSync(dir,{recursive:true,force:true})}}
console.log(JSON.stringify({sourceSha256:sha(readFileSync(fileURLToPath(import.meta.url))),oldBinarySha256:sha(readFileSync(old)),candidateBinarySha256:sha(readFileSync(candidate)),old:run(old,'--defer-final-lf'),candidate:run(candidate,'--stage-range-scripts')},null,2));
