import {readFileSync} from 'node:fs';
const reports=process.argv.slice(2).map(p=>JSON.parse(readFileSync(p,'utf8')));
if(reports.length<2)throw Error('Pass baseline.json and candidate report paths');
const [baseline,...candidates]=reports;
const measured=x=>x.results.filter(r=>!r.name.startsWith('harness control '));
const valid=x=>x.controlVerified&&x.complete?.status===0&&!x.error;
const base=measured(baseline),names=new Set(base.map(r=>r.name));
console.log(JSON.stringify(candidates.map(candidate=>{
 const rows=measured(candidate),byName=new Map(rows.map(r=>[r.name,r]));
 const comparable=baseline.wptRevision===candidate.wptRevision&&JSON.stringify(baseline.resources)===JSON.stringify(candidate.resources)&&valid(baseline)&&valid(candidate)&&names.size===base.length&&byName.size===rows.length&&base.length===rows.length&&base.every(r=>byName.has(r.name));
 return {engine:candidate.engine,mode:candidate.mode,comparable,summary:candidate.summary,
  ...(comparable?{different:base.filter(r=>r.status!==byName.get(r.name).status).map(r=>({name:r.name,baseline:r.status,candidate:byName.get(r.name).status}))}:{reason:candidate.error??candidate.complete?.message??'Missing completion or differing test inventory'})};
}),null,2));
