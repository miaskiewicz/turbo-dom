import {readFileSync,writeFileSync,mkdirSync,copyFileSync,unlinkSync,rmSync} from 'node:fs';
import {join,dirname,basename} from 'node:path';
import {createHash} from 'node:crypto';
import {pathToFileURL} from 'node:url';
const repo='/Users/grzegorz/.codex/worktrees/mutation-sweep-bc12/turbo-dom',out='/private/tmp/mutation-sweep-bc12ae6ec',wpt='/private/tmp/wpt-e4262470',art='/private/tmp/full-mode-bc12ae6ec/artifacts';
const {dispatch}=await import(pathToFileURL(join(repo,'harness/dom-wpt/dispatch.mjs')));
const {NODE_DOCUMENT_CASES}=await import(pathToFileURL(join(repo,'harness/dom-wpt/nodes-document-worker.mjs')));
const {runWorker}=await import(pathToFileURL(join(repo,'harness/dom-wpt/worker-process.mjs')));
const {workerRequiresResources}=await import(pathToFileURL(join(repo,'harness/dom-wpt/battery-run.mjs')));
const {validModeEvidence,CONFORMANCE_ENV}=await import(pathToFileURL(join(repo,'harness/dom-wpt/conformance-mode.mjs')));
const sha=b=>createHash('sha256').update(b).digest('hex'),hash=p=>sha(readFileSync(p));
const reps=JSON.parse(readFileSync(join(out,'route-representatives.json'))).rows;
const tools={probe:join(art,'parity_probe'),documentProbe:join(art,'wpt_document_probe'),asyncProbe:join(art,'wpt_async_probe'),classicProbe:join(art,'wpt_classic_probe')};
const dir=join(out,'resource-controls');mkdirSync(dir,{recursive:false});mkdirSync(join(dir,'raw'));
const comment='\n/* frozen sweep resource-byte negative control; original WPT unchanged */\n';writeFileSync(join(dir,'harness-append.txt'),comment);
const records=[],baselines=[];
function save(){writeFileSync(join(dir,'records.json'),JSON.stringify({kind:'Actual worker resource-boundary controls on private WPT copies; no authored semantic certification',sourceCommit:'bc12ae6ec3988a9a7b1d0eb2c55c0d9cb55a2530',evidenceKind:'resource-integrity-only',limits:['Original WPT root is unchanged. Changed copies refresh expected hashes deliberately to distinguish worker source pins from caller-supplied closure checks.','A worker accepting refreshed changed bytes is an escape at this isolated worker boundary, not a bypass of the original pinned production preflight.','No authored semantic mutation or whole-route certification is claimed.'],baselines,records},null,2)+'\n');}
async function execute(id,rep,root,expected){const row={source:rep.source,url:rep.url,type:'testharness',support:{[rep.engine]:'reviewed'}};const route=dispatch(row,rep.engine,tools,NODE_DOCUMENT_CASES);if(!route||route.script!==rep.worker)throw Error('actual baseline route drift');const args=[root,...route.args,...(workerRequiresResources(route.script,row)?[JSON.stringify(expected)]:[])];const script=join(repo,'harness/dom-wpt',route.script);const run=await runWorker(script,args,{timeout:16000,env:{[CONFORMANCE_ENV]:rep.mode}});const serial={...run,...(run.error?{error:{name:run.error.name,message:run.error.message,code:run.error.code}}:{})};const file=join(dir,'raw',id+'.json');writeFileSync(file,JSON.stringify(serial,null,2)+'\n');let report=null;try{report=JSON.parse(run.stdout);}catch{}return{run,report,execution:{script,scriptSha256:hash(script),args,env:{[CONFORMANCE_ENV]:rep.mode},rawFile:file,rawSha256:hash(file)},modeValid:validModeEvidence(run.execution,rep.engine,rep.mode)};}
for(let i=0;i<reps.length;i++){
 const rep=reps[i],id=String(i).padStart(2,'0')+'-'+rep.engine+'-'+rep.mode+'-'+rep.worker.replace('.mjs',''),root=join(dir,'temporary-'+id);mkdirSync(root);
 try{
  for(const name of Object.keys(rep.baseline.resources)){const path=join(root,name);mkdirSync(dirname(path),{recursive:true});copyFileSync(join(wpt,name),path);if(hash(path)!==rep.baseline.resources[name])throw Error('original resource drift');}
  const baseline=await execute(id+'-positive',rep,root,rep.baseline.resources),same=baseline.report?.complete?.status===0&&!baseline.report?.outcome?.match(/unsupported|error|timeout/)&&JSON.stringify(baseline.report.results?.map(x=>[x.name,x.status]))===JSON.stringify(rep.baseline.results.map(x=>[x.name,x.status]));
  // Bind the positive to the actual worker mode receipt.
  const modeValid=validModeEvidence(baseline.run.execution,rep.engine,rep.mode);const baselineSuccess=!!same&&modeValid;
  baselines.push({id,engine:rep.engine,mode:rep.mode,route:rep.worker,source:rep.source,variant:rep.url,baselineSuccess,sameNamedStatuses:!!same,modeValid,execution:baseline.execution});
  const target='resources/testharness.js',path=join(root,target),original=readFileSync(path);
  for(const operation of ['missing-harness-copy-refreshed-closure','changed-harness-copy-refreshed-hash']){
   const expected={...rep.baseline.resources};let mutatedSha256=null;
   if(operation.startsWith('missing')){unlinkSync(path);delete expected[target];}else{writeFileSync(path,Buffer.concat([original,Buffer.from(comment)]));mutatedSha256=hash(path);expected[target]=mutatedSha256;}
   const controlId=id+'-'+operation;let result='unexecuted',witness='positive control failed',actual=null;
   if(baselineSuccess){actual=await execute(controlId,rep,root,expected);const r=actual.report;const text=(r?.reason??'')+'\n'+actual.run.stderr;const resourceRejection=(r?.resourceMismatch===true)||(/resource|harness|snapshot|preflight|ENOENT|unreviewed|pinned|fixture|unsupported script/i.test(text)&&((r&&['harness-error','unsupported'].includes(r.outcome))||actual.run.status!==0));
    const accepted=actual.run.status===0&&r?.complete?.status===0&&Array.isArray(r.results)&&!['harness-error','unsupported','timeout'].includes(r.outcome);
    if(resourceRejection){result='caught';witness=r?.reason??actual.run.stderr;}else if(accepted){result='escaped';witness='worker accepted private mutated resource copy with caller-refreshed expected closure/hash';}else witness='mutant did not reach a classified resource-boundary outcome';
   }
   records.push({id:controlId,engine:rep.engine,mode:rep.mode,route:rep.worker,source:rep.source,variant:rep.url,operation,target,evidenceKind:'resource-integrity-only',baselineSuccess,mutantExecuted:!!actual,result,witness,originalSha256:sha(original),mutatedSha256,expectedResources:expected,execution:actual?.execution??null,scope:'worker resource integrity only; no authored semantic mutation claim'});save();console.log(JSON.stringify({id:controlId,result,witness:String(witness).slice(0,200)}));writeFileSync(path,original);
  }
 }finally{rmSync(root,{recursive:true,force:true});}
}
save();console.log(JSON.stringify({done:true,records:records.length,results:records.reduce((a,r)=>(a[r.result]=(a[r.result]??0)+1,a),{})}));
