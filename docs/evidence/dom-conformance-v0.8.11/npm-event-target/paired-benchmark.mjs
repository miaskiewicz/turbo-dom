import {spawnSync} from 'node:child_process';
import {writeFileSync} from 'node:fs';
const base='/private/tmp/turbo-dom-event-baseline', candidate='/Users/grzegorz/.codex/worktrees/issue-640-static-native/turbo-dom';
const median=a=>{const s=[...a].sort((x,y)=>x-y);return (s[(s.length-1)>>1]+s[s.length>>1])/2};
const pairs=[];
for(let i=0;i<12;i++) {
  const order=i%2?[candidate,base]:[base,candidate], results={};
  for(const path of order) {
    const run=spawnSync(process.execPath,['/private/tmp/event-target-long-benchmark.mjs',path,'listener'],{encoding:'utf8',timeout:30000});
    if(run.status!==0)throw Error(run.stderr||`exit ${run.status}`);
    const row=JSON.parse(run.stdout);if(row.count!==1010000)throw Error('listener count mismatch');
    results[path===base?'baseline':'candidate']=row.samples;
  }
  pairs.push({order:i%2?'candidate-first':'baseline-first',...results});
}
const baseMedians=pairs.map(p=>median(p.baseline.slice(1))),candidateMedians=pairs.map(p=>median(p.candidate.slice(1)));
const report={node:process.version,iterationsPerSample:200000,pairs,baselineMedianMs:median(baseMedians),candidateMedianMs:median(candidateMedians),pairedMedianDeltaPercent:median(pairs.map((p,i)=>(candidateMedians[i]/baseMedians[i]-1)*100))};
writeFileSync('/private/tmp/npm-event-target-private-vs-baseline-long.json',JSON.stringify(report,null,2));
console.log(JSON.stringify({pairs:pairs.length,baselineMedianMs:report.baselineMedianMs,candidateMedianMs:report.candidateMedianMs,pairedMedianDeltaPercent:report.pairedMedianDeltaPercent,artifact:'/private/tmp/npm-event-target-private-vs-baseline-long.json'}));
