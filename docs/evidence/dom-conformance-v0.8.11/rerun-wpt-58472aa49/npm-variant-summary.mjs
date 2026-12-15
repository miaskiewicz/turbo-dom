// Reproduce the npm summary from the five exact saved reports.
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gunzipSync} from 'node:zlib';

const specs=[
  ['new npm','280b99970072cc67edef7317fe21bb00ec63f9bd032ad653bacd8e8d42ca133e'],
  ['old npm','8876d80e60805af9dc4f4b70cb82be1f07beb35fa4b35f379e12281a532b39bb'],
  ['new comparison','ab4af5b7b4d819ce07b5780f348a43267d7a728649c9d58ae7ffa806bbf7c674'],
  ['old comparison','a372a7cd36c6b653807c98fcba6e26a8f4a28b012a48621aee55127735503d73'],
  ['new Chrome','4a1f8e647019e275b4c2a5f0eca07d05d8bdf2566a12bc9518a46efb9b944ccd'],
];
const defaults=['npm-report.json.gz','../rerun-wpt-d3650594c/npm.json.gz','npm-vs-chrome.json.gz','npm-vs-chrome-d365.json.gz','chrome-report.json.gz'].map(path=>new URL(path,import.meta.url));
const paths=process.argv.length===2 ? defaults : process.argv.slice(2);
if(paths.length!==specs.length) throw Error('Usage: node npm-variant-summary.mjs NEW_NPM OLD_NPM NEW_COMPARE OLD_COMPARE NEW_CHROME');
const inputs=paths.map((path,i)=>{const input=readFileSync(path),bytes=input[0]===0x1f && input[1]===0x8b ? gunzipSync(input) : input,hash=createHash('sha256').update(bytes).digest('hex');if(hash!==specs[i][1])throw Error(`${specs[i][0]} hash mismatch`);return JSON.parse(bytes);});
const [latest,old,comparison,previous,chrome]=inputs;
const selection='2a3bf3127e6f7b9f613343575af7e1a3c84dcf49a84ec6f905dbd7c4712722c3';
if(latest.implementation!=='58472aa49693b454fe9426f339bc5ae14bae9c8f' || latest.selection?.sha256!==selection || old.selection?.sha256!==selection || chrome.selection?.sha256!==selection || latest.reports.length!==401 || old.reports.length!==401)throw Error('wrong source or frozen selection');
function counts(report,comp) {
  const compared=new Set(comp.variants.filter(v=>v.outcome==='compared').map(v=>v.variant));
  const clean=r=>r.results.length>0 && r.results.every(x=>x.status===0);
  const failures={};for(const row of comp.subtests)if(row.status!==0)failures[row.outcome]=(failures[row.outcome]??0)+1;
  return {variants:report.reports.length,comparedVariants:compared.size,uncomparableVariants:comp.variants.length-compared.size,zeroFailureAll:report.reports.filter(clean).length,zeroFailureCompared:report.reports.filter(r=>compared.has(r.variant)&&clean(r)).length,comparedFailingSubtestsByClass:failures,comparisonCounts:comp.counts};
}
const chromeRows=new Map(chrome.reports.map(r=>[r.variant,r]));
const uncomparable=comparison.variants.filter(v=>v.outcome==='uncomparable').map(v=>{
  const rows=chromeRows.get(v.variant)?.results;if(!rows)throw Error('missing Chrome row');
  const names=new Map();for(const r of rows)names.set(r.name,(names.get(r.name)??0)+1);
  return {variant:v.variant,reason:v.reason,chromeNonpassCount:rows.filter(r=>r.status!==0).length,duplicateNameCount:[...names.values()].filter(n=>n>1).length};
});
if(uncomparable.length!==15 || uncomparable.some(x=>x.chromeNonpassCount===0 || x.duplicateNameCount!==0))throw Error('unexpected Chrome classification');
const key=r=>JSON.stringify([r.variant,r.name]);
const a=new Map(previous.subtests.map(r=>[key(r),r])),b=new Map(comparison.subtests.map(r=>[key(r),r]));
if(a.size!==previous.subtests.length || b.size!==comparison.subtests.length)throw Error('duplicate compared subtest');
const transitions={};let shared=0;for(const [k,v] of a){const next=b.get(k);if(!next)continue;shared++;const t=`${v.outcome} -> ${next.outcome}`;transitions[t]=(transitions[t]??0)+1;}
const result={kind:'frozen 401 WPT summary; host-adapted outcomes remain provisional',selectionSha256:selection,inputs:Object.fromEntries(specs),new:counts(latest,comparison),old:counts(old,previous),sameNamedSubtests:{shared,onlyOld:a.size-shared,onlyNew:b.size-shared,outcomeTransitions:transitions},uncomparable,specNote:'Chrome nonpass alone does not establish a spec deviation. Use reviewed source-backed deviation records.'};
process.stdout.write(JSON.stringify(result,null,2)+'\n');
