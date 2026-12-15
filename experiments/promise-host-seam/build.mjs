import {processTarget} from './target.mjs';
import {spawnSync} from 'node:child_process';
import {mkdirSync, copyFileSync, readFileSync, writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {fileURLToPath} from 'node:url';
import {dirname, resolve} from 'node:path';
const [nodePrefix, nodeGyp] = process.argv.slice(2);
if (!nodePrefix || !nodeGyp) throw Error('Usage: build.mjs NODE_PREFIX NODE_GYP_JS');
const root = dirname(fileURLToPath(import.meta.url));
const target=processTarget(process);
if(!target)throw Error('Unsupported or unknown native target');
const headers=readFileSync(resolve(nodePrefix,'include/node/node_version.h'),'utf8');
const abi=/^#define NODE_MODULE_VERSION\s+([0-9]+)/m.exec(headers)?.[1];
if(abi!==process.versions.modules)throw Error('Node headers do not match the running Node ABI');
const run = spawnSync(process.execPath, [nodeGyp, 'rebuild', `--nodedir=${resolve(nodePrefix)}`], {cwd:root, stdio:'inherit'});
if (run.error) throw run.error;
if (run.status !== 0) process.exit(run.status ?? 1);
const suffix = `node-v${process.versions.modules}.${target}`;
mkdirSync(resolve(root, 'payloads'), {recursive:true});
const output = resolve(root, 'payloads', `promise-host.${suffix}.node`);
copyFileSync(resolve(root, 'build/Release/promise_host.node'), output);
const sha = path => createHash('sha256').update(readFileSync(path)).digest('hex');
const receipt = {node:process.version, v8:process.versions.v8, modules:process.versions.modules,
  platform:process.platform, arch:process.arch, target, sourceSha256:sha(resolve(root,'promise_host.cc')),
  binarySha256:sha(output), output, note:'Local proof; this binary is not in the npm package.'};
writeFileSync(resolve(root,'payloads',`${suffix}.json`), JSON.stringify(receipt,null,2)+'\n');
console.log(receipt);
