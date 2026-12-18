import { createEnvironment } from '../../../../src/runtime/index.mjs';
import { performance } from 'node:perf_hooks';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
const env = createEnvironment();
const median = values => values.sort((a,b) => a-b)[values.length >> 1];
const sample = (fn, iterations) => {
  for (let i=0;i<20;i++) fn();
  const rounds=[];
  for (let r=0;r<7;r++) {
    const start=performance.now();
    for (let i=0;i<iterations;i++) fn();
    rounds.push((performance.now()-start)/iterations);
  }
  return median(rounds);
};
try {
  const root=env.document.createElement('div').attachShadow({mode:'closed'});
  const lookup=env.window.DocumentFragment.prototype.getElementById;
  const rows=[];
  for (const size of [100,1000,2000]) {
    root.innerHTML='<span id="first"></span>'+'<span></span>'.repeat(size-2)+'<span id="last"></span>';
    for (const id of ['first','last','missing']) rows.push({size,id,
      fragmentMethodMs:sample(()=>lookup.call(root,id),200),
      existingShadowMethodMs:sample(()=>root.getElementById(id),200)});
  }
  console.log(JSON.stringify({node:process.version,platform:process.platform,arch:process.arch,
    sourceSha256:createHash('sha256').update(readFileSync(new URL('../../../../src/runtime/dom.mjs',import.meta.url))).digest('hex'),
    note:'Median of seven rounds, 200 scalar lookups per round after 20 warmups. Existing ShadowRoot lookup is a local reference; Fragment previously had no method. No wall-clock threshold is asserted.',rows},null,2));
} finally { env.reset(); }
