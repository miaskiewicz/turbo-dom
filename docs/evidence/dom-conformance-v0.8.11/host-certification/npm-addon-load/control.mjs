import {readFileSync,writeFileSync,mkdtempSync,rmSync,realpathSync} from 'node:fs';
import {spawnSync,execFileSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {join,resolve,relative,isAbsolute,sep} from 'node:path';
import {tmpdir} from 'node:os';
import {fileURLToPath} from 'node:url';
import {workerRequiresResources} from '../../../../../harness/dom-wpt/battery-run.mjs';
const repo=resolve(fileURLToPath(new URL('../../../../..',import.meta.url)));
const root='/private/tmp/turbo-dom-wpt-checkout',manifestPath='/private/tmp/host-manifest-release-8f6256114.json';
const expectedManifest='375cbe427f0db0b1276a2bc1100779a0e4f4530d3a45d168c128f47ed8cf3a32',expectedSource='8f6256114d09992485446cb8bbfb29145a114e8b';
const sha=bytes=>createHash('sha256').update(bytes).digest('hex'),fileHash=path=>sha(readFileSync(path));
if(fileHash(manifestPath)!==expectedManifest)throw Error('manifest drift');
if(execFileSync('git',['-C',repo,'rev-parse','HEAD'],{encoding:'utf8'}).trim()!==expectedSource || execFileSync('git',['-C',repo,'status','--porcelain','--untracked-files=no'],{encoding:'utf8'}).trim())throw Error('source drift');
if(execFileSync('git',['-C',root,'rev-parse','HEAD'],{encoding:'utf8'}).trim()!=='e4262470e942d456c363f674c6b5eec749845aca' || execFileSync('git',['-C',root,'status','--porcelain','--untracked-files=no'],{encoding:'utf8'}).trim())throw Error('WPT source drift');
function checkResources(resources) {
 for(const [name,digest] of Object.entries(resources)) {
  const path=realpathSync(resolve(root,name)),rel=relative(root,path);
  if(!rel || rel==='..' || rel.startsWith('..'+sep) || isAbsolute(rel) || fileHash(path)!==digest)throw Error('resource drift: '+name);
 }
}
const manifest=JSON.parse(readFileSync(manifestPath,'utf8'));
if(manifest.identity.implementation!==expectedSource || manifest.selection.count!==401)throw Error('manifest identity mismatch');
const groups=new Map();for(const row of manifest.variants) {const route=row.hosts.npm.route;if(!groups.has(route.script))groups.set(route.script,row);}
const preload=fileURLToPath(new URL('./load-preload.cjs',import.meta.url)),preloadSha256=fileHash(preload);
const temp=mkdtempSync(join(tmpdir(),'npm-load-observation-'));
try {
 const observations=[];
 for(const [script,row] of groups) {
  const host=row.hosts.npm,worker=join(repo,'harness/dom-wpt',script);
  if(fileHash(worker)!==host.workerSha256)throw Error('worker drift: '+script);
  const reportRow={source:row.source,url:row.url,type:'testharness'};
  const args=[worker,root,...host.route.args,...(workerRequiresResources(script,reportRow)?[JSON.stringify(host.resources)]:[])];
  const env={...process.env};delete env.NODE_OPTIONS;delete env.TURBO_DOM_LOAD_AUDIT_LOG;
  checkResources(host.resources);
  const baseline=spawnSync(process.execPath,args,{cwd:repo,env,encoding:'utf8',timeout:30000,maxBuffer:8*1024*1024});
  checkResources(host.resources);
  const log=join(temp,'loads.jsonl');writeFileSync(log,'');
  const observed=spawnSync(process.execPath,args,{cwd:repo,env:{...env,NODE_OPTIONS:'--require='+preload,TURBO_DOM_LOAD_AUDIT_LOG:log},encoding:'utf8',timeout:30000,maxBuffer:8*1024*1024});
  checkResources(host.resources);
  const parse=run=>{try{return JSON.parse(run.stdout)}catch{return null}};
  const baseReport=parse(baseline),observedReport=parse(observed);
  let loads=[],logError=null;try {loads=readFileSync(log,'utf8').split('\n').filter(Boolean).map(line=>JSON.parse(line));} catch(error) {logError=error.message;}
  observations.push({source:row.source,url:row.url,script,workerSha256:host.workerSha256,resources:host.resources,
    baseline:{status:baseline.status,signal:baseline.signal,error:baseline.error?.message??null,stderr:baseline.stderr,report:baseReport,...(baseReport?{}:{stdout:baseline.stdout})},
    instrumented:{status:observed.status,signal:observed.signal,error:observed.error?.message??null,stderr:observed.stderr,report:observedReport,loads,logError,...(observedReport?{}:{stdout:observed.stdout})},
    sameReport:!!baseReport && !!observedReport && JSON.stringify(baseReport)===JSON.stringify(observedReport)});
 }
 if(fileHash(manifestPath)!==expectedManifest || fileHash(preload)!==preloadSha256 || execFileSync('git',['-C',repo,'rev-parse','HEAD'],{encoding:'utf8'}).trim()!==expectedSource || execFileSync('git',['-C',repo,'status','--porcelain','--untracked-files=no'],{encoding:'utf8'}).trim() || execFileSync('git',['-C',root,'rev-parse','HEAD'],{encoding:'utf8'}).trim()!=='e4262470e942d456c363f674c6b5eec749845aca' || execFileSync('git',['-C',root,'status','--porcelain','--untracked-files=no'],{encoding:'utf8'}).trim())throw Error('source, manifest or preload changed during audit');
 for(const [script,row] of groups)if(fileHash(join(repo,'harness/dom-wpt',script))!==row.hosts.npm.workerSha256)throw Error('worker drift after run: '+script);
 console.log(JSON.stringify({sourceCommit:expectedSource,manifestSha256:expectedManifest,preloadSha256,nodePath:process.execPath,nodeSha256:fileHash(process.execPath),note:'Instrumented CommonJS .node loads only; no binary-to-source or actual mapped-byte proof.',observations},null,2));
} finally {rmSync(temp,{recursive:true,force:true});}
