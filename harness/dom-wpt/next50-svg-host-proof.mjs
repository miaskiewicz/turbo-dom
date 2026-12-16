import {readFileSync,realpathSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import {resolve} from 'node:path';
import {SVG_XML_ASSERTION_SOURCES} from './npm-xml-assertion-guard.mjs';
import {validWindowHost} from './cohorts/npm-window-events.mjs';
import {WPT_REVISION} from './official-manifest.mjs';
const base=fileURLToPath(new URL('.',import.meta.url));
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
export function collectSvgHostProof(root){
  const reports=[];
  for(const mode of ['chrome-158','spec'])for(const [file,pin]of Object.entries(SVG_XML_ASSERTION_SOURCES)){
    const resources=Object.fromEntries([file,'resources/testharness.js','resources/testharnessreport.js'].map(name=>[name,sha(readFileSync(resolve(root,name)))]));
    if(resources[file]!==pin)throw Error('SVG source differs from pin');
    const run=spawnSync(process.execPath,[resolve(base,'npm-xml-worker.mjs'),root,file,'/'+file,JSON.stringify(resources)],{env:{...process.env,TURBO_DOM_WPT_CONFORMANCE:mode},encoding:'utf8',timeout:15000,maxBuffer:8_000_000});
    if(run.status!==0)throw Error(run.stderr||String(run.error));
    const report=JSON.parse(run.stdout);
    if(!validWindowHost('npm',report)||report.complete?.status!==0||report.results?.length!==1||report.results.some(row=>row.status!==0))throw Error('SVG worker proof failed');
    for(const [name,hash]of Object.entries(resources))if(sha(readFileSync(resolve(root,name)))!==hash)throw Error('SVG resource changed during run');
    reports.push({mode,report});
  }
  const files=['next50-svg-host-proof.mjs','npm-xml-worker.mjs','npm-xml-host.mjs','npm-xml-assertion-guard.mjs','cohorts/npm-window-events.mjs'];
  return {schema:1,kind:'real npm split-VM SVG worker controls; not a full WPT battery',wptRevision:WPT_REVISION,sourceHashes:Object.fromEntries(files.map(file=>[file,sha(readFileSync(resolve(base,file)))])),reports};
}
if(process.argv[1]&&fileURLToPath(import.meta.url)===realpathSync(process.argv[1])){
  if(!process.argv[2])throw Error('usage: next50-svg-host-proof.mjs WPT_ROOT');
  process.stdout.write(JSON.stringify(collectSvgHostProof(process.argv[2]),null,2)+'\n');
}
