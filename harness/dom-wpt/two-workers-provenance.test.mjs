import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
const sha=value=>createHash('sha256').update(value).digest('hex');
for(const generated of [false,true]) test(`${generated?'generated npm':'blank native'} worker rejects changed source and helpers`,()=>{
  const root=mkdtempSync(join(tmpdir(),'wpt-input-check-'));
  try {
    const file=generated?'dom/nodes/NodeList-live-mutations.window.js':'dom/traversal/NodeFilter-constants.html';
    const source=generated?'// META: script=/resources/helper.js\ntest(()=>{},"x")':'<script src="/resources/testharness.js"></script><script src="/resources/testharnessreport.js"></script><script src="/resources/helper.js"></script>';
    const inputs={[file]:source,'resources/testharness.js':'','resources/testharnessreport.js':'','resources/helper.js':''};
    for(const [name,value] of Object.entries(inputs)){mkdirSync(dirname(join(root,name)),{recursive:true});writeFileSync(join(root,name),value)}
    const expected=Object.fromEntries(Object.entries(inputs).map(([name,value])=>[name,sha(value)]));
    const marker=join(root,'called'),probe=join(root,'probe');
    writeFileSync(probe,`#!/bin/sh\ntouch '${marker}'\nexit 1\n`,{mode:0o755});
    const worker=fileURLToPath(new URL(generated?'./nodes-generated-worker.mjs':'./browser-env-worker.mjs',import.meta.url));
    for(const name of Object.keys(inputs)){
      writeFileSync(join(root,name),inputs[name]+' ');
      const args=generated?[worker,root,file,'/dom/nodes/NodeList-live-mutations.window.html',JSON.stringify(expected)]:[worker,root,file,probe,JSON.stringify(expected)];
      const run=spawnSync(process.execPath,args,{encoding:'utf8',timeout:3000});
      assert.equal(run.status,0,run.stderr);
      const result=JSON.parse(run.stdout);assert.equal(result.resourceMismatch,true,name);assert.deepEqual(result.results,[]);assert.equal(existsSync(marker),false);
      writeFileSync(join(root,name),inputs[name]);
    }
  } finally {rmSync(root,{recursive:true,force:true});}
});
