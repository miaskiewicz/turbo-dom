import {performance} from 'node:perf_hooks';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {loadPromiseHost} from './host.mjs';
const host=loadPromiseHost();
if(!host.available)throw Error(`No faithful seam: ${host.reason}`);
const [output,countArg='20000']=process.argv.slice(2),count=Number(countArg);
if(!output||!Number.isSafeInteger(count)||count<1000)throw Error('Usage: benchmark.mjs OUTPUT [COUNT>=1000]');
const then=Promise.prototype.then,apply=Reflect.apply,noop=()=>{};
const paths={js:(p)=>apply(then,p,[noop,noop]),native:(p)=>host.react(p,noop,noop)};
async function trial(attach,size,settled){
  globalThis.gc?.();
  let resolve;const promise=settled?Promise.resolve(1):new Promise(done=>{resolve=done;});
  const start=performance.now();
  for(let i=0;i<size;i++)attach(promise);
  const registered=performance.now();
  if(resolve)resolve(1);
  await Promise.resolve();
  return {registerMs:registered-start,registerAndDrainMs:performance.now()-start};
}
for(const fn of Object.values(paths))await trial(fn,5000,true);
const samples={settled:{js:[],native:[]},pending:{js:[],native:[]}};
for(let run=0;run<7;run++)for(const settled of [true,false])for(const name of run%2?['native','js']:['js','native'])samples[settled?'settled':'pending'][name].push(await trial(paths[name],count,settled));
const median=values=>values.toSorted((a,b)=>a-b)[Math.floor(values.length/2)];
const summary=Object.fromEntries(Object.entries(samples).map(([state,paths])=>[state,Object.fromEntries(Object.entries(paths).map(([name,values])=>[name,{registerMicrosecondsPerReaction:median(values.map(v=>v.registerMs))*1000/count,registerAndDrainMicrosecondsPerReaction:median(values.map(v=>v.registerAndDrainMs))*1000/count}]))]));
const receipt={node:process.version,v8:process.versions.v8,abi:process.versions.modules,platform:process.platform,arch:process.arch,reactionsPerTrial:count,trials:7,explicitGc:typeof globalThis.gc==='function',sourceSha256:createHash('sha256').update(readFileSync(new URL('./promise_host.cc',import.meta.url))).digest('hex'),summary,samples,note:'Local registration microbenchmark on ordinary unmodified Promises. Not an end-to-end product result or a comparison on poisoned constructors.'};
writeFileSync(output,JSON.stringify(receipt,null,2)+'\n',{flag:'wx'});console.log(summary);
