// Read registry status only. This helper never publishes.
import {spawnSync} from 'node:child_process';
import {readFileSync,appendFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {parseArgs} from 'node:util';

export function classifyNpmView(result, version) {
  if(result.error||result.signal||!Number.isInteger(result.status)||result.status<0)throw Error('npm registry query did not exit normally; refusing to infer absence');
  let body;
  try {body=JSON.parse(result.stdout);} catch {throw Error('npm registry query returned unrecognized JSON; refusing to infer absence');}
  if(result.status===0) {
    if(body!==version)throw Error('npm registry version identity mismatch; refusing to infer publication');
    return 'published';
  }
  if(body&&typeof body==='object'&&!Array.isArray(body)&&Object.keys(body).length===1&&body.error&&typeof body.error==='object'&&!Array.isArray(body.error)&&body.error.code==='E404')return 'absent';
  throw Error('npm registry query failed without structured E404; refusing to infer absence');
}

export function releaseStatus(info, run=spawnSync) {
  if(info?.name!=='@miaskiewicz/turbo-dom'||typeof info.version!=='string'||!/^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(info.version))throw Error('Unexpected release package identity');
  const args=['view',info.name+'@'+info.version,'version','--json','--registry=https://registry.npmjs.org','--@miaskiewicz:registry=https://registry.npmjs.org'];
  const result=run('npm',args,{encoding:'utf8',timeout:60000,maxBuffer:1024*1024});
  return {name:info.name,version:info.version,status:classifyNpmView(result,info.version)};
}

if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)) {
  try {
    const {values}=parseArgs({options:{'package-json':{type:'string',default:'package.json'}}});
    const result=releaseStatus(JSON.parse(readFileSync(values['package-json'],'utf8')));
    if(process.env.GITHUB_OUTPUT)appendFileSync(process.env.GITHUB_OUTPUT,'skip='+String(result.status==='published')+'\n');
    console.log(JSON.stringify(result));
  } catch(error) {console.error(error.message);process.exitCode=1;}
}
