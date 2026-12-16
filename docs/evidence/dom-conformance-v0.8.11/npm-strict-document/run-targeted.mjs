import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {pathToFileURL} from 'node:url';
import {execFileSync} from 'node:child_process';
const [repo,wpt,out]=process.argv.slice(2);if(!out)throw Error('usage REPO WPT NEW_OUT');mkdirSync(out);
const hash=bytes=>createHash('sha256').update(bytes).digest('hex');
const {runWorker}=await import(pathToFileURL(repo+'/harness/dom-wpt/worker-process.mjs'));
const {validModeEvidence}=await import(pathToFileURL(repo+'/harness/dom-wpt/conformance-mode.mjs'));
const packed=JSON.parse(gunzipSync(readFileSync(repo+'/docs/evidence/dom-conformance-v0.8.11/full-mode-bc12ae6ec/raw-files.json.gz')));
const chrome=JSON.parse(packed['chrome-report.json']).reports;
const code=['src/runtime/dom.mjs','src/runtime/conformance.mjs','src/runtime/collections.mjs','src/runtime/window.mjs','harness/dom-wpt/npm-classic-worker.mjs','harness/dom-wpt/nodes-generated-worker.mjs','harness/dom-wpt/nodes-npm-authored-worker.mjs','turbo-dom-parser.darwin-arm64.node'];
const hashes=Object.fromEntries(code.map(x=>[x,hash(readFileSync(repo+'/'+x))]));
const summary=[];
for(const mode of ['chrome-158','spec'])for(const row of JSON.parse(packed['npm-'+mode+'-report.json']).reports.filter(x=>/DOMImplementation-createDocument[.]html|Document-cloneNode-base-url-xml[.]window[.]js/.test(x.file))){
 for(const [file,sha]of Object.entries(row.resources))if(hash(readFileSync(wpt+'/'+file))!==sha)throw Error('changed fixture '+file);
 const worker=row.execution.script.split('/').at(-1);
 const args=worker==='npm-classic-worker.mjs'?[wpt,row.file,row.variant]:(worker==='nodes-generated-worker.mjs'||worker==='npm-xml-worker.mjs')?[wpt,row.file,row.variant,JSON.stringify(row.resources)]:[wpt,row.file,JSON.stringify(row.resources)];
 const env={TURBO_DOM_WPT_CONFORMANCE:mode};const run=await runWorker(repo+'/harness/dom-wpt/'+worker,args,{timeout:15000,env});
 const label=mode+'-'+row.file.split('/').at(-1);
 writeFileSync(out+'/'+label+'.json',JSON.stringify({command:{worker,args,env,timeout:15000},run},null,2)+'\n',{flag:'wx'});
 if(run.status!==0||run.error||!validModeEvidence(run.execution,'npm',mode))throw Error('invalid worker '+label);
 const result=JSON.parse(run.stdout);if(result.complete?.status!==0||result.results.length!==row.results.length)throw Error('incomplete '+label);
 const before=new Map(row.results.map(x=>[x.name,x.status]));const oracle=chrome.find(x=>x.variant===row.variant);if(!oracle)throw Error('no Chrome variant');const controls=new Map(oracle.results.map(x=>[x.name,x.status]));const changes=[],differences=[];
 for(const x of result.results){if(!before.has(x.name)||!controls.has(x.name))throw Error('unknown name');if(x.status!==before.get(x.name))changes.push({name:x.name,before:before.get(x.name),after:x.status});if(x.status!==controls.get(x.name))differences.push({name:x.name,candidate:x.status,chrome:controls.get(x.name),message:x.message});before.delete(x.name);}
 if(before.size||changes.some(x=>x.before!==1||x.after!==0)||Object.entries(result.resources??row.resources).some(([x,v])=>row.resources[x]!==v))throw Error('inventory/regression '+label);
 summary.push({mode,file:row.file,variant:row.variant,worker,validMode:true,complete:result.complete,total:result.results.length,pass:result.results.filter(x=>x.status===0).length,changes,chromeDifferences:differences});
}
for(const [x,h]of Object.entries(hashes))if(hash(readFileSync(repo+'/'+x))!==h)throw Error('source changed '+x);
writeFileSync(out+'/identity.json',JSON.stringify({base:execFileSync('git',['rev-parse','HEAD'],{cwd:repo,encoding:'utf8'}).trim(),node:process.version,sourceAndPayload:hashes,sourceDiffSha256:hash(execFileSync('git',['diff','HEAD','--','src/runtime/dom.mjs'],{cwd:repo})),wpt:'e4262470e942d456c363f674c6b5eec749845aca',chromeOracle:'retained pinned Chrome report from full-mode-bc12ae6ec, no new browser WPT process',chromeReportSha256:hash(packed['chrome-report.json'])},null,2)+'\n');
writeFileSync(out+'/summary.json',JSON.stringify(summary,null,2)+'\n');console.log(summary.map(x=>({mode:x.mode,file:x.file,total:x.total,improved:x.changes.length,chromeDifferences:x.chromeDifferences.length})));
