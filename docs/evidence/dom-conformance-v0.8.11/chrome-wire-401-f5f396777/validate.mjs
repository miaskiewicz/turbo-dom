import {readFileSync,writeFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';
import {execFileSync} from 'node:child_process';
const [repo,out]=process.argv.slice(2),mod=async file=>import(pathToFileURL(resolve(repo,'harness/dom-wpt',file))),[{readJournal},{validChromeDelivery},{selectedListDigest},{summarizeBatteryReports}]=await Promise.all([mod('run-journal.mjs'),mod('chrome-delivery.mjs'),mod('common-selection.mjs'),mod('battery-run.mjs')]);
const sha=b=>createHash('sha256').update(b).digest('hex'),bytes=readFileSync(resolve(out,'chrome-report.json')),report=JSON.parse(bytes),jBytes=readFileSync(resolve(out,'chrome-journal.jsonl')),journal=readJournal(jBytes.toString('utf8')),frozen=JSON.parse(readFileSync(resolve(out,'frozen-selection.json'))),identity=JSON.parse(readFileSync(resolve(out,'after-identity.json')));
const eq=(a,b)=>{if(JSON.stringify(a)!==JSON.stringify(b))throw Error('evidence mismatch')};
if(report.implementation!==identity.sourceCommit||report.sourceState.dirty||journal.state!=='recorded'||journal.records.length!==401||report.reports.length!==401)throw Error('incomplete/dirty oracle');eq(journal.records,report.reports);eq(journal.footer.totals,report.totals);eq(summarizeBatteryReports(journal.header.variants,report.reports,'chrome'),report.totals);
if(selectedListDigest(report.reports,true)!==frozen.selectionSha256||report.selection.sha256!==frozen.selectionSha256)throw Error('frozen selection changed');
for(const row of report.reports)if(row.outcome!=='complete'||row.complete?.status!==0||!validChromeDelivery(row)||row.chromeDelivery.errors.length||row.browserVersion!=='158.0.8127.88')throw Error('invalid fresh oracle row '+row.variant);
const oldBase=process.argv[4];let oldStockVerified=false;
if(oldBase){const oldManifest=JSON.parse(execFileSync('git',['-C',repo,'show','03587ede5:docs/evidence/dom-conformance-v0.8.11/stock-dual-mode-869f0c1e2/manifest.json'],{maxBuffer:16*1024*1024}));
for(const [label,old]of Object.entries(oldManifest.runs)){if(sha(readFileSync(resolve(oldBase,label+'-report.json')))!==old.reportSha256||sha(readFileSync(resolve(oldBase,label+'-journal.jsonl')))!==old.journalSha256)throw Error('old stock changed '+label);}oldStockVerified=true;}
const named=report.reports.flatMap(row=>row.results),counts=named.reduce((o,row)=>(o[row.status]=(o[row.status]??0)+1,o),{}),deliveryModels=[...new Set(report.reports.map(r=>r.chromeDelivery.model))];
const result={kind:'Validated fresh raw-wire Chrome158 oracle; not full DOM/spec certification',sourceCommit:report.implementation,variants:401,complete:401,deliveryErrors:0,harnessErrors:0,timeouts:0,journalRecords:401,namedSubtests:named.length,rawNamedSubtestsByStatus:counts,deliveryModels,selection:report.selection,reportSha256:sha(bytes),journalSha256:sha(jBytes),previousStockNotChanged:oldStockVerified,note:'WPT status1 results stay failures. No old stock row is relabeled or rescued.'};writeFileSync(resolve(out,'validation.json'),JSON.stringify(result,null,2)+'\n');console.log(JSON.stringify(result,null,2));
