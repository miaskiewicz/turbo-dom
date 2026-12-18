// Resource and route audit only. No fixture execution or host certification.
import {createHash} from 'node:crypto';
import {readFileSync,realpathSync,statSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {resolve,sep} from 'node:path';
import {fileURLToPath} from 'node:url';
import {dispatch} from './dispatch.mjs';
import {provisionalHost} from './battery-plan.mjs';
import {NODE_DOCUMENT_CASES} from './nodes-document-worker.mjs';
import {expectsWindowHost} from './cohorts/npm-window-events.mjs';

const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const tools={chrome:'configured',playwright:'configured',probe:'configured',documentProbe:'configured',asyncProbe:'configured',classicProbe:'configured'};
const count=(rows,key)=>Object.fromEntries([...new Set(rows.map(row=>row[key]))].sort().map(value=>[value,rows.filter(row=>row[key]===value).length]));

export function auditHostInventory(archivePath,wptRoot) {
  const bytes=readFileSync(archivePath),archive=JSON.parse(gunzipSync(bytes));
  const preflight=JSON.parse(archive['preflight.json']),root=realpathSync(wptRoot),cache=new Map(),rows=[];
  const selection=preflight.commonVariants.map(row=>`${row.source}\0${row.url}`).sort();
  const observe=name=>{
    if(cache.has(name))return cache.get(name);
    let result;
    try{
      if(!name||name.startsWith('/')||name.split('/').some(part=>!part||part==='.'||part==='..'))throw Error('noncanonical resource path');
      const path=realpathSync(resolve(root,name));
      if(!path.startsWith(root+sep)||!statSync(path).isFile())throw Error('resource escapes root or is not a file');
      const data=readFileSync(path);result={sha256:sha(data),bytes:data.length};
    }catch(error){result={error:error.message};}
    cache.set(name,result);return result;
  };
  for(const engine of ['npm','browserEnv']){
    const report=JSON.parse(archive[`${engine}-chrome-158-report.json`]);
    if(JSON.stringify(report.reports.map(row=>`${row.file}\0${row.variant}`).sort())!==JSON.stringify(selection))throw Error(`${engine} selection differs from frozen preflight`);
    for(const row of report.reports){
      const route=dispatch({source:row.file,url:row.variant,type:row.type,support:{npm:'reviewed',browserEnv:'reviewed'}},engine,tools,NODE_DOCUMENT_CASES);
      const resourceChecks=Object.entries(row.resources??{}).map(([name,expected])=>({name,expected,...observe(name),matched:observe(name).sha256===expected}));
      const missingClosure=!Object.hasOwn(row.resources??{},row.file)||!Object.hasOwn(row.resources??{},'resources/testharness.js');
      rows.push({engine,file:row.file,variant:row.variant,route:route?.script??null,configuredRoute:!!route,
        retainedOutcome:row.outcome,retainedRows:row.results.length,provisional:provisionalHost(engine,route),
        needsWindowProof:expectsWindowHost(engine,row.file),retainedWindowModel:row.windowHost?.model??null,
        clock:row.clock??null,retainedGeneratedVmProof:row.generatedHost??null,
        resourceState:missingClosure?'missing-closure':resourceChecks.every(check=>check.matched)?'matched-retained-report':'mismatch',resourceChecks,
        behavioralValidation:'not-established-by-this-audit'});
    }
  }
  return {kind:'frozen401 retained-report resource and current route audit; no WPT executed',
    archive:{sha256:sha(bytes),bytes:bytes.length},revision:preflight.revision,
    retainedImplementation:preflight.implementation,variantsPerEngine:selection.length,
    summary:Object.fromEntries(['npm','browserEnv'].map(engine=>{const cells=rows.filter(row=>row.engine===engine);return [engine,{cells:cells.length,routes:count(cells,'route'),provisional:count(cells,'provisional'),resourceState:count(cells,'resourceState')}]})),
    distinctResourcePaths:cache.size,rows,
    limits:['Resource matches refer to retained report bytes and current WPT files. They do not prove current runtime execution.',
      'Configured routes do not establish host fidelity. Per-route behavioral proof must be reviewed separately.',
      'The retained source revision differs from this audit implementation; archived scores are not rewritten.']};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
  if(process.argv.length!==4)throw Error('Usage: host-inventory-audit.mjs RAW_ARCHIVE_JSON_GZ WPT_ROOT');
  process.stdout.write(JSON.stringify(auditHostInventory(process.argv[2],process.argv[3]),null,2)+'\n');
}
