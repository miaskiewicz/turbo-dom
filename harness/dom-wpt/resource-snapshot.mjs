// Freeze only the resources approved by preflight, before test code can run.
import { createHash } from 'node:crypto';
import { readFileSync, realpathSync } from 'node:fs';
import { resolve, sep } from 'node:path';
export function snapshotResources(rootArg, file, expected) {
  const root=realpathSync(rootArg), observed={}, frozen=new Map();
  if (!expected || typeof expected !== 'object' || Array.isArray(expected) || !Object.hasOwn(expected,file) || !Object.hasOwn(expected,'resources/testharness.js')) throw Error('missing preflight resource closure');
  for(const [name,hash] of Object.entries(expected)) {
    if (!name || name.startsWith('/') || name.split('/').some(part=>!part || part==='.' || part==='..') || !/^[a-f0-9]{64}$/.test(hash)) throw Error('invalid preflight resource entry');
    const path=realpathSync(resolve(root,name));
    if(!path.startsWith(root+sep)) throw Error('resource outside WPT root');
    const bytes=readFileSync(path), actual=createHash('sha256').update(bytes).digest('hex');
    observed[name]=actual;
    if(actual!==hash) { const error=Error(`resource differs from preflight: ${name}`); error.observedResources={...observed}; throw error; }
    frozen.set('/'+name,bytes);
  }
  return {frozen,observed};
}
