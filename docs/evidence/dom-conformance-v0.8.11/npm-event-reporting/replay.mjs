import {readFileSync,writeFileSync,mkdirSync,existsSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {pathToFileURL} from 'node:url';
import {execFileSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
const [repo,out]=process.argv.slice(2),wpt='/private/tmp/wpt-e4262470';
const git=(...args)=>execFileSync('git',['-C',repo,...args],{encoding:'utf8'}).trim(),hash=bytes=>createHash('sha256').update(bytes).digest('hex');
assert.ok(!existsSync(out));assert.equal(git('status','--porcelain'),'');
const source=git('rev-parse','HEAD'),sourceTree=git('rev-parse','HEAD^{tree}');
const binaries={'turbo-dom-parser.darwin-arm64.node':'4fde401f26e1b00eba73623087eb89c8a5a1ab52045112ad12e170bb0754e937','native-css/turbo-dom-css.darwin-arm64.node':'93b399664495458358e2e0f25ad11ac9ff4572e16a0c945a6124bd98c84a0553'};
for(const[name,sha]of Object.entries(binaries))assert.equal(hash(readFileSync(repo+'/'+name)),sha);
const {runWorker}=await import(pathToFileURL(repo+'/harness/dom-wpt/worker-process.mjs'));
const {snapshotResources}=await import(pathToFileURL(repo+'/harness/dom-wpt/resource-snapshot.mjs'));
const {validModeEvidence}=await import(pathToFileURL(repo+'/harness/dom-wpt/conformance-mode.mjs'));
const archive=JSON.parse(gunzipSync(readFileSync(repo+'/docs/evidence/dom-conformance-v0.8.11/full-mode-bc12ae6ec/raw-files.json.gz')));
mkdirSync(out);let count=0;
for(const mode of ['chrome-158','spec'])for(const row of JSON.parse(archive[`npm-${mode}-report.json`]).reports.filter(row=>['Event-dispatch-click','Event-dispatch-throwing','event-global-set-before','window-extends-event-target'].some(name=>row.file.includes(name)))){
 const observed=snapshotResources(wpt,row.file,row.resources).observed,script=row.execution.script.split('/').at(-1);
 assert.deepEqual(observed,row.resources);
 const args=script==='nodes-generated-worker.mjs'?[wpt,row.file,row.variant,JSON.stringify(observed)]:[wpt,row.file,JSON.stringify(observed)];
 const run=await runWorker(repo+'/harness/dom-wpt/'+script,args,{timeout:16000,env:{TURBO_DOM_WPT_CONFORMANCE:mode}});
 assert.equal(run.status,0,run.stderr);assert.equal(validModeEvidence(run.execution,'npm',mode),true);assert.deepEqual(snapshotResources(wpt,row.file,row.resources).observed,observed);
 const data=JSON.parse(run.stdout);assert.equal(data.complete.status,0);assert.deepEqual(data.results.map(item=>item.name),row.results.map(item=>item.name));
 writeFileSync(out+'/'+mode+'-'+row.file.split('/').at(-1)+'.json',JSON.stringify({source,sourceTree,mode,file:row.file,variant:row.variant,resourceSnapshotAtRun:observed,workerResourceEcho:data.resources!==undefined,run},null,2)+'\n',{flag:'wx'});count++;
}
assert.equal(count,8);assert.equal(git('rev-parse','HEAD'),source);assert.equal(git('status','--porcelain'),'');for(const[name,sha]of Object.entries(binaries))assert.equal(hash(readFileSync(repo+'/'+name)),sha);
console.log(JSON.stringify({source,sourceTree,runs:count,binaries}));
