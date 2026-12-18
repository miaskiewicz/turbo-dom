import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';import {resolve,join} from 'node:path';import {pathToFileURL} from 'node:url';import {gunzipSync} from 'node:zlib';import {createHash} from 'node:crypto';
const [repoArg,wptArg,outArg]=process.argv.slice(2),repo=resolve(repoArg),wpt=resolve(wptArg),out=resolve(outArg);
const {runWorker}=await import(pathToFileURL(join(repo,'harness/dom-wpt/worker-process.mjs')));const {validModeEvidence}=await import(pathToFileURL(join(repo,'harness/dom-wpt/conformance-mode.mjs')));
const packed=JSON.parse(gunzipSync(readFileSync(join(repo,'docs/evidence/dom-conformance-v0.8.11/full-mode-candidates-f5f396777/raw-files.json.gz'))));
mkdirSync(out);const rows=[];
for(const mode of ['chrome-158','spec']){
 const old=JSON.parse(packed['npm-'+mode+'-report.json']).reports;
 for(const before of old.filter(x=>x.file?.startsWith('dom/lists/DOMTokenList-'))){
  for(const [name,sha]of Object.entries(before.resources))if(createHash('sha256').update(readFileSync(join(wpt,name))).digest('hex')!==sha)throw Error('resource drift '+name);
  const run=await runWorker(join(repo,'harness/dom-wpt/worker.mjs'),[wpt,before.file,JSON.stringify(before.resources)],{timeout:15000,env:{TURBO_DOM_WPT_CONFORMANCE:mode}});
  const label=mode+'-'+before.file.split('/').at(-1);writeFileSync(join(out,label+'.json'),JSON.stringify(run,null,2)+'\n',{flag:'wx'});
  if(run.status!==0||run.error)throw Error('workerfailed '+label);const result=JSON.parse(run.stdout);if(result.complete?.status!==0||!validModeEvidence(run.execution,'npm',mode))throw Error('invalid completion/mode '+label);
  if(result.results.length!==before.results.length)throw Error('count changed');const expected=new Map(before.results.map(x=>[x.name,x])),changes=[];
  for(const row of result.results){const prior=expected.get(row.name);if(!prior)throw Error('missing/duplicate name');expected.delete(row.name);if(row.status!==prior.status)changes.push({name:row.name,before:prior.status,after:row.status});}
  if(expected.size)throw Error('lost names');const n=before.file.endsWith('DOMTokenList-coverage-for-attributes.html')?41:0;if(changes.length!==n||changes.some(x=>x.before!==1||x.after!==0))throw Error('unexpected status delta '+label);
  const summary={mode,file:before.file,total:result.results.length,pass:result.results.filter(x=>x.status===0).length,fail:result.results.filter(x=>x.status===1).length,changes};rows.push(summary);writeFileSync(join(out,'summary.json'),JSON.stringify(rows,null,2)+'\n');console.log(JSON.stringify({...summary,changes:changes.length}));
 }
}
if(rows.length!==10)throw Error('wrong variant count');
