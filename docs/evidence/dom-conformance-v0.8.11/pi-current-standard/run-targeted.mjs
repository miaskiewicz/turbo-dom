import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {execFileSync} from 'node:child_process';
const [repoArg,wptArg,outArg,nativeArg]=process.argv.slice(2);
if(!repoArg||!wptArg||!outArg)throw Error('usage: node run-targeted.mjs REPO WPT NEW_OUT [NATIVE_DOCUMENT_PROBE]');
const repo=resolve(repoArg),wpt=resolve(wptArg),out=resolve(outArg);
const {runWorker}=await import(pathToFileURL(join(repo,'harness/dom-wpt/worker-process.mjs')));
const {validModeEvidence}=await import(pathToFileURL(join(repo,'harness/dom-wpt/conformance-mode.mjs')));
const packed=JSON.parse(gunzipSync(readFileSync(join(repo,'docs/evidence/dom-conformance-v0.8.11/stock-dual-mode-869f0c1e2/raw-files.json.gz'))));
mkdirSync(out);
const digest=path=>createHash('sha256').update(readFileSync(path)).digest('hex');
const modules=['src/runtime/dom.mjs','src/runtime/conformance.mjs','test/fixtures/pi-current-standard.js','scripts/pi-current-standard-probe.js','crates/turbo-dom/src/rtdom/pi_pseudoattrs.rs','crates/turbo-dom/src/rtdom/tree.rs','crates/turbo-dom-browser-env/src/pi_attributes.rs','turbo-dom-parser.darwin-arm64.node','native-css/turbo-dom-css.darwin-arm64.node'];
const hashes=Object.fromEntries(modules.map(x=>[x,digest(join(repo,x))]));
writeFileSync(join(out,'identity.json'),JSON.stringify({node:process.version,sourceCommit:execFileSync('git',['rev-parse','HEAD'],{cwd:repo,encoding:'utf8'}).trim(),sourceStatus:execFileSync('git',['status','--porcelain'],{cwd:repo,encoding:'utf8'}),trackedDiffSha256:createHash('sha256').update(execFileSync('git',['diff','HEAD','--binary'],{cwd:repo,maxBuffer:16*1024*1024})).digest('hex'),modules:hashes,...(nativeArg?{nativeProbeSha256:digest(resolve(nativeArg))}:{})},null,2)+'\n',{flag:'wx'});
const files=['processing-instruction-attributes.html','processing-instruction-attributes-clone-and-range.html','processing-instruction-attributes-greater-than.html'].map(x=>'dom/nodes/'+x);
const summaries=[];
for(const engine of nativeArg?['npm','browserEnv']:['npm'])for(const mode of ['chrome-158','spec']){
 const baseline=packed[`${engine}-${mode}-journal.jsonl`].trim().split('\n').map(x=>JSON.parse(x)).filter(x=>x.kind==='variant').map(x=>x.report);
 for(const file of files){
  const old=baseline.find(x=>x.file===file);if(!old)throw Error('missing baseline '+file);
  for(const [name,sha]of Object.entries(old.resources))if(createHash('sha256').update(readFileSync(join(wpt,name))).digest('hex')!==sha)throw Error('changed pinned resource '+name);
  const script=engine==='npm'?'nodes-npm-authored-worker.mjs':'nodes-document-worker.mjs';
  const args=[wpt,file,...(engine==='npm'?[]:[resolve(nativeArg)]),JSON.stringify(old.resources)];
  const run=await runWorker(join(repo,'harness/dom-wpt',script),args,{timeout:15000,env:{TURBO_DOM_WPT_CONFORMANCE:mode}});
  const label=`${engine}-${mode}-${file.split('/').at(-1)}`;
  writeFileSync(join(out,label+'.json'),JSON.stringify(run,null,2)+'\n',{flag:'wx'});
  if(run.status!==0||run.error)throw Error('worker failed '+label);
  const result=JSON.parse(run.stdout);
  if(result.complete?.status!==0||!validModeEvidence(run.execution,engine,mode))throw Error('invalid completion/mode '+label);
  const prior=new Map(old.results.map(x=>[x.name,x]));
  if(prior.size!==old.results.length||result.results.length!==old.results.length)throw Error('missing/duplicate names '+label);
  const changes=[];for(const row of result.results){const before=prior.get(row.name);if(!before)throw Error('unknown name');if(row.status!==before.status)changes.push({name:row.name,before:before.status,after:row.status});prior.delete(row.name);}
  if(prior.size)throw Error('missing names');
  const expected=mode==='spec'&&file.endsWith('/processing-instruction-attributes.html')?16:0;
  if(changes.length!==expected||changes.some(x=>x.before!==1||x.after!==0))throw Error('unexpected status delta '+label);
  summaries.push({engine,mode,file,total:result.results.length,pass:result.results.filter(x=>x.status===0).length,fail:result.results.filter(x=>x.status===1).length,changes});
 }
}
writeFileSync(join(out,'summary.json'),JSON.stringify(summaries,null,2)+'\n',{flag:'wx'});
for(const [name,sha]of Object.entries(hashes))if(digest(join(repo,name))!==sha)throw Error('source/artifact changed during replay '+name);
console.log(JSON.stringify(summaries.map(({changes,...x})=>({...x,improved:changes.length})),null,2));
