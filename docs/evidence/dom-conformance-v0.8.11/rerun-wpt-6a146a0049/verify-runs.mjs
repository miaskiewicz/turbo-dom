import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {readJournal} from '/Users/grzegorz/github-flux/turbo-dom/harness/dom-wpt/run-journal.mjs';
import {selectedListDigest,sameSelectedReports} from '/Users/grzegorz/github-flux/turbo-dom/harness/dom-wpt/common-selection.mjs';
import {summarizeBatteryReports} from '/Users/grzegorz/github-flux/turbo-dom/harness/dom-wpt/battery-run.mjs';
const base='/private/tmp/dom-full-6a146a0049',all={},summary={kind:'Frozen 401 local WPT battery, with adapted host results; no full DOM or host certification',engines:{}};
const eq=(a,b)=>{if(JSON.stringify(a)!==JSON.stringify(b))throw Error('mismatch')};
for(const engine of ['npm','browserEnv','chrome']) {
 const bytes=readFileSync(`${base}/${engine}-report.json`),report=JSON.parse(bytes),jBytes=readFileSync(`${base}/${engine}-journal.jsonl`),journal=readJournal(jBytes.toString('utf8'));
 if(journal.state!=='recorded'||journal.records.length!==401||report.reports.length!==401||report.sourceState.dirty)throw Error('incomplete or dirty battery');
 eq(journal.records,report.reports);eq(journal.footer.totals,report.totals);
 eq(summarizeBatteryReports(journal.header.variants,report.reports,engine),report.totals);
 if(selectedListDigest(report.reports,true)!==report.selection.sha256)throw Error('selection digest mismatch');
 all[engine]=report;
 const rows=report.reports.flatMap(r=>r.outcome==='complete'?r.results:[]),count=status=>rows.filter(r=>r.status===status).length;
 const diagnostic=report.reports.filter(r=>r.outcome!=='complete').map(r=>({file:r.file,variant:r.variant,outcome:r.outcome,error:r.error,reason:r.reason,execution:r.execution,workerOutput:r.workerOutput}));
 const elapsed=report.reports.map(r=>r.execution.elapsedMs).sort((a,b)=>a-b);
 summary.engines[engine]={implementation:report.implementation,selection:report.selection,totals:report.totals,completeRows:{pass:count(0),fail:count(1),timeout:count(2),notRun:count(3),precondition:count(4),all:rows.length},journal:{state:journal.state,records:journal.records.length,lines:jBytes.toString('utf8').trimEnd().split('\n').length},reportSha256:createHash('sha256').update(bytes).digest('hex'),journalSha256:createHash('sha256').update(jBytes).digest('hex'),execution:{sumElapsedMs:elapsed.reduce((a,b)=>a+b,0),minMs:elapsed[0],medianMs:elapsed[Math.floor(elapsed.length/2)],maxMs:elapsed.at(-1),traceMissing:report.reports.filter(r=>!r.execution?.trace?.some(t=>t.stage==='started')).length,traceTruncated:report.reports.filter(r=>r.execution.traceTruncated).length,cleanupErrors:report.reports.filter(r=>r.execution.cleanup.errors.length).length,slowest:report.reports.toSorted((a,b)=>b.execution.elapsedMs-a.execution.elapsedMs).slice(0,5).map(r=>({file:r.file,elapsedMs:r.execution.elapsedMs,outcome:r.outcome}))},diagnostic};
}
if(!sameSelectedReports(all.npm,all.chrome)||!sameSelectedReports(all.browserEnv,all.chrome))throw Error('host selection differs');
writeFileSync(base+'/run-validation.json',JSON.stringify(summary,null,2)+'\n');
console.log(JSON.stringify(summary,null,2));
