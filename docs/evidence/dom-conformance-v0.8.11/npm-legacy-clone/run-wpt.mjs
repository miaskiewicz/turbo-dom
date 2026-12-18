import{readFileSync,writeFileSync,mkdirSync}from'node:fs';import{createHash}from'node:crypto';import{gunzipSync}from'node:zlib';import{resolve,join}from'node:path';import{pathToFileURL}from'node:url';
const[repoArg,wptArg,outArg]=process.argv.slice(2),repo=resolve(repoArg),wpt=resolve(wptArg),out=resolve(outArg),sha=x=>createHash('sha256').update(x).digest('hex');
const{runWorker}=await import(pathToFileURL(join(repo,'harness/dom-wpt/worker-process.mjs'))),{validModeEvidence}=await import(pathToFileURL(join(repo,'harness/dom-wpt/conformance-mode.mjs')));
const packed=JSON.parse(gunzipSync(readFileSync(join(repo,'docs/evidence/dom-conformance-v0.8.11/full-mode-bc12ae6ec/raw-files.json.gz'))));mkdirSync(out);const summary=[];
for(const mode of['chrome-158','spec'])for(const file of['dom/nodes/Node-cloneNode.html','dom/nodes/Node-cloneNode-svg.html']){
 const report=JSON.parse(packed['npm-'+mode+'-report.json']),before=report.reports.find(row=>row.file===file);
 for(const[path,hash]of Object.entries(before.resources))if(sha(readFileSync(join(wpt,path)))!==hash)throw Error('resource drift '+path);
 const run=await runWorker(join(repo,'harness/dom-wpt/worker.mjs'),[wpt,file,JSON.stringify(before.resources)],{timeout:15000,env:{TURBO_DOM_WPT_CONFORMANCE:mode}});
 const name=mode+'-'+file.split('/').at(-1);writeFileSync(join(out,name+'.json'),JSON.stringify(run,null,2)+'\n',{flag:'wx'});
 if(run.status!==0||run.error)throw Error('worker exit '+name);const after=JSON.parse(run.stdout);if(after.complete?.status!==0||!validModeEvidence(run.execution,'npm',mode))throw Error('completion/mode '+name);
 const names=new Map(before.results.map(row=>[row.name,row]));if(after.results.length!==names.size)throw Error('count changed');const changes=[];
 for(const row of after.results){const prior=names.get(row.name);if(!prior)throw Error('unknown/duplicate name');names.delete(row.name);if(row.status!==prior.status)changes.push({name:row.name,before:prior.status,after:row.status});}
 if(names.size||changes.length!==(file.endsWith('-svg.html')?1:7)||changes.some(row=>row.before!==1||row.after!==0))throw Error('unexpected changes '+JSON.stringify(changes));
 const entry={mode,file,total:after.results.length,pass:after.results.filter(row=>row.status===0).length,fail:after.results.filter(row=>row.status===1).length,changes,resources:before.resources};summary.push(entry);writeFileSync(join(out,'summary.json'),JSON.stringify(summary,null,2)+'\n');console.log(JSON.stringify({...entry,changes:changes.length}));
}
