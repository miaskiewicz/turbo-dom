import {test} from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {spawnSync} from 'node:child_process';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {fileURLToPath} from 'node:url';

// Opt in only with a clean, matching 401 preflight and explicit local artifacts.
test('real 401 CLI generates, verifies and rejects recorded identity drift', {skip:!process.env.HOST_MANIFEST_INTEGRATION,timeout:600000},()=>{
 const required=['HOST_MANIFEST_WPT','HOST_MANIFEST_PREFLIGHT','HOST_MANIFEST_ARTIFACTS','HOST_MANIFEST_FROZEN'];
 for(const name of required)assert.ok(process.env[name],name+' required');
 const dir=mkdtempSync(join(tmpdir(),'host-inventory-cli-'));
 try {
  const cli=fileURLToPath(new URL('./host-manifest.mjs',import.meta.url)),file=join(dir,'manifest.json');
  const common=['--wpt',process.env.HOST_MANIFEST_WPT,'--frozen',process.env.HOST_MANIFEST_FROZEN,'--preflight',process.env.HOST_MANIFEST_PREFLIGHT,'--artifacts',process.env.HOST_MANIFEST_ARTIFACTS];
  const run=args=>spawnSync(process.execPath,[cli,...common,...args],{encoding:'utf8',timeout:240000,maxBuffer:2_000_000});
  let result=run(['--output',file]);assert.equal(result.status,0,result.stderr);
  result=run(['--verify',file]);assert.equal(result.status,0,result.stderr);
  const original=JSON.parse(readFileSync(file,'utf8'));assert.equal(original.variants.length,401);
  const mutations=[
   [m=>{m.variants[0].hosts.npm.workerSha256='0'.repeat(64)},/worker drift/],
   [m=>{m.variants[0].hosts.npm.resources[m.variants[0].source]='0'.repeat(64)},/resource drift/],
   [m=>{m.artifacts.native.sha256='0'.repeat(64)},/artifact drift/],
   [m=>{m.variants[0].hosts.npm.status='certified'},/resource drift/],
  ];
  for(const [mutate,error] of mutations) {const changed=structuredClone(original);mutate(changed);writeFileSync(file,JSON.stringify(changed,null,2)+'\n');result=run(['--verify',file]);assert.notEqual(result.status,0);assert.match(result.stderr,error);}
  result=spawnSync(process.execPath,[cli,'--wpt',process.env.HOST_MANIFEST_WPT],{encoding:'utf8',timeout:10000});assert.notEqual(result.status,0);assert.match(result.stderr,/missing --frozen/);
 } finally {rmSync(dir,{recursive:true,force:true});}
});
