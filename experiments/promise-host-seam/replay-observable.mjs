import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../../src/runtime/index.mjs';
import {loadPromiseHost} from './host.mjs';
const [sourcePath,controlPath,output,parser='native']=process.argv.slice(2);
if(!sourcePath||!controlPath||!output)throw Error('Usage: replay-observable.mjs ORIGINAL_PROBE PINNED_CONTROL OUTPUT [native|wasm]');
const host=loadPromiseHost();
if(!host.available)throw Error(`No faithful seam: ${host.reason}`);
const source=readFileSync(sourcePath,'utf8');
const pinned=JSON.parse(readFileSync(controlPath,'utf8'));
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
if(sha(source)!==pinned.probeSha256)throw Error('Original control source hash mismatch');
const start=source.indexOf('async function probe('),end=source.indexOf('\nconst candidate=',start);
if(start<0||end<0)throw Error('Unexpected original probe layout');
const probe=new Function(`return (${source.slice(start,end)})`)();
const env=createEnvironment(undefined,{parser});
let candidate;
try{candidate=await probe(env.window,globalThis.gc);}finally{env.reset();}
const result={kind:'Explicit experimental source integration; not a packaged capability',node:process.version,v8:process.versions.v8,abi:process.versions.modules,parser,
 originalProbeSha256:sha(source),pinnedControlSha256:sha(readFileSync(controlPath)),seamSourceSha256:sha(readFileSync(new URL('./promise_host.cc',import.meta.url))),
 runtimeSourceSha256:sha(readFileSync(new URL('../../src/runtime/observable.mjs',import.meta.url))),candidate,expected:pinned.chrome,equal:JSON.stringify(candidate)===JSON.stringify(pinned.chrome)};
writeFileSync(output,JSON.stringify(result,null,2)+'\n',{flag:'wx'});
console.log({node:result.node,parser,equal:result.equal,species:candidate.promiseSpecies,constructorReads:candidate.promiseConstructorReads});
if(!result.equal)process.exitCode=1;
