import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { nativeClassicPlan, runClassicProbe } from '../../../../harness/dom-wpt/ranges-classic-worker.mjs';
const root=process.env.WPT_CHECKOUT, old=process.env.WPT_OLD_CLASSIC_PROBE, candidate=process.env.WPT_CLASSIC_PROBE;
if(!root||!old||!candidate)throw Error('set WPT_CHECKOUT, WPT_OLD_CLASSIC_PROBE and WPT_CLASSIC_PROBE');
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const file='dom/ranges/Range-set.html';
function run(binary,deferred){const plan=nativeClassicPlan(root,file);plan.scripts[plan.scripts.length-1]=`test(()=>{},JSON.stringify([document.body.childNodes.length,document.body.lastChild.nodeName]));`;if(!deferred)delete plan.deferredTail;const result=runClassicProbe(plan,binary);if(result.complete?.status!==0||result.results.length!==1)throw Error('native setup control failed');return {resources:result.resources,tail:result.classicHost?.parserTail??null,setup:JSON.parse(result.results[0].name)};}
console.log(JSON.stringify({sourceSha256:sha(readFileSync(fileURLToPath(import.meta.url))),oldBinarySha256:sha(readFileSync(old)),candidateBinarySha256:sha(readFileSync(candidate)),old:run(old,false),candidate:run(candidate,true)},null,2));
