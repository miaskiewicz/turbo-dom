import {spawnSync} from 'node:child_process';
import {mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {validateFrozenSelection} from './common-selection.mjs';
import {WPT_REVISION} from './official-manifest.mjs';
const args=process.argv.slice(2);
if(args.includes('--help')){
 console.log('Usage: node harness/dom-wpt/next50-run.mjs --out FRESH_DIRECTORY --wpt WPT --engine chrome|npm|browserEnv [battery tool/profile flags]\nRuns the exact candidate 50 through the existing battery one URL at a time. Unsupported routes and errors stay visible. Does not change the dom-401 release controller.');
 process.exit(0);
}
const index=args.indexOf('--out'),outArg=args[index+1];
if(index<0||!outArg||outArg.startsWith('--'))throw Error('--out requires a fresh directory');
const forwarded=args.filter((_,i)=>i!==index&&i!==index+1);
if(forwarded.some(x=>['--only','--common-selection','--frozen-selection','--journal','--execute'].includes(x)))throw Error('selection and journal flags are owned by this runner');
const engine=forwarded[forwarded.indexOf('--engine')+1];
if(!['chrome','npm','browserEnv'].includes(engine))throw Error('engine must be chrome, npm or browserEnv');
const selection=JSON.parse(readFileSync(new URL('./suites/dom-next50/selection.json',import.meta.url)));
validateFrozenSelection(selection,selection.variants,WPT_REVISION);
const out=resolve(outArg);mkdirSync(out);
writeFileSync(resolve(out,'selection.json'),JSON.stringify(selection,null,2)+'\n');
const battery=fileURLToPath(new URL('./battery-run.mjs',import.meta.url)),reports=[];
let baselineIdentity=null,coherentSource=true,domConformance=null;
for(const [i,row]of selection.variants.entries()){
 const name=String(i+1).padStart(2,'0');
 const run=spawnSync(process.execPath,[battery,'--execute',...forwarded,'--only',row.url],{encoding:'utf8',timeout:120000,maxBuffer:64*1024*1024});
 writeFileSync(resolve(out,name+'.stdout.json'),run.stdout??'');
 writeFileSync(resolve(out,name+'.stderr.txt'),run.stderr??'');
 let result;
 try{
  const data=JSON.parse(run.stdout);
  if(data.reports?.length!==1||data.reports[0].file!==row.source||data.reports[0].variant!==row.url)throw Error('battery returned another selection');
  const identity=JSON.stringify({implementation:data.implementation,sourceState:data.sourceState,binaryHashes:data.binaryHashes});
  baselineIdentity??=identity;
  const identityMatches=baselineIdentity===identity;
  coherentSource&&=identityMatches;domConformance=data.domConformance;
  result={source:row.source,url:row.url,exitCode:run.status,identityMatches,report:data.reports[0],sourceState:data.sourceState,binaryHashes:data.binaryHashes,implementation:data.implementation};
 }catch(error){result={source:row.source,url:row.url,exitCode:run.status,outcome:'runner-error',error:run.error?.message??error.message};}
 reports.push(result);
 writeFileSync(resolve(out,'results.json'),JSON.stringify({kind:'DOM next50 candidate execution',selectionSha256:selection.selectionSha256,engine,domConformance,coherentSource,reports},null,2)+'\n');
 console.error(`${name}/50 ${result.report?.outcome??result.outcome} ${row.url}`);
}
if(!coherentSource||reports.some(x=>!x.report||x.report.outcome!=='complete'||x.report.complete?.status!==0||x.report.results?.some(row=>row.status!==0)))process.exitCode=2;
