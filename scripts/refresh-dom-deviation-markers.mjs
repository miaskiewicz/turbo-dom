import {readFileSync,writeFileSync,realpathSync} from 'node:fs';
import {dirname,resolve,isAbsolute,sep} from 'node:path';
import {fileURLToPath} from 'node:url';
import {validateDeviations,validateCodeMarkers} from '../harness/dom-wpt/deviations.mjs';

// Move existing references only; unknown and ambiguous markers remain errors.
export function refreshMarkerLines(registry,readSource){
  const updated=structuredClone(registry);
  for(const row of updated.records){
    if(!/^[a-z0-9][a-z0-9-]*$/.test(row.id))throw new Error('invalid deviation id');
    for(const location of [row.code,...(row.additionalCode??[])]){
      const marker=new RegExp(`DOM-DEVIATION:${row.id}(?=[:\\s]|$)`);
      const matches=readSource(location.path).split('\n').flatMap((line,index)=>marker.test(line)?[index+1]:[]);
      if(matches.length!==1)throw new Error(`${row.id}: expected one marker in ${location.path}, found ${matches.length}`);
      location.line=matches[0];
    }
  }
  return updated;
}
function main(){
  const root=realpathSync(resolve(dirname(fileURLToPath(import.meta.url)),'..'));
  const registryPath=resolve(root,'harness/dom-wpt/deviations.json');
  const registry=JSON.parse(readFileSync(registryPath,'utf8'));
  const updated=refreshMarkerLines(registry,path=>{
    if(typeof path!=='string'||isAbsolute(path)||path.split('/').includes('..'))throw new Error('invalid repository path');
    const target=realpathSync(resolve(root,path));
    if(!target.startsWith(root+sep))throw new Error('path outside repository');
    return readFileSync(target,'utf8');
  });
  validateDeviations(root,updated);
  validateCodeMarkers(root,updated);
  writeFileSync(registryPath,JSON.stringify(updated,null,2)+'\n');
  console.log('Refreshed and validated exact DOM deviation marker lines');
}
if(process.argv[1]&&fileURLToPath(import.meta.url)===realpathSync(process.argv[1]))main();
