import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const digest = value => createHash('sha256').update(value).digest('hex');
for (const [workerName, file] of [
  ['nodes-document-worker.mjs', 'dom/nodes/Node-childNodes-cache.html'],
  ['events-document-worker.mjs', 'dom/events/Event-dispatch-target-moved.html'],
  ['browser-env-document.mjs', 'dom/ranges/Range-stringifier.html'],
  ['ranges-load-worker.mjs', 'dom/ranges/Range-intersectsNode-2.html'],
  ['xml-browser-env-worker.mjs', 'dom/nodes/Document-createProcessingInstruction-xhtml.xhtml'],
  ['events-synchronous-async-worker.mjs', 'dom/events/Event-initEvent.html'],
]) test(`${workerName} rejects changed inputs before native probe`, () => {
  const root=mkdtempSync(join(tmpdir(),'wpt-native-input-'));
  try {
    const inputs={
      [file]:'<script src="/resources/testharness.js"></script><script src="/resources/testharnessreport.js"></script><script src="/resources/helper.js"></script>',
      'resources/testharness.js':'', 'resources/testharnessreport.js':'', 'resources/helper.js':'',
    };
    for (const [name,value] of Object.entries(inputs)) { mkdirSync(join(root,name,'..'),{recursive:true}); writeFileSync(join(root,name),value); }
    const expected=Object.fromEntries(Object.entries(inputs).map(([name,value])=>[name,digest(value)]));
    const marker=join(root,'called'), probe=join(root,'probe');
    writeFileSync(probe,`#!/bin/sh\ntouch '${marker}'\nexit 1\n`);chmodSync(probe,0o755);
    const worker=fileURLToPath(new URL('./'+workerName,import.meta.url));
    for (const name of Object.keys(inputs)) {
      writeFileSync(join(root,name),inputs[name]+' ');
      const run=spawnSync(process.execPath,[worker,root,file,probe,JSON.stringify(expected)],{encoding:'utf8',timeout:3000});
      assert.equal(run.status,0,run.stderr);
      const result=JSON.parse(run.stdout);
      assert.equal(result.outcome,'harness-error');
      assert.equal(result.resourceMismatch,true);
      assert.equal(existsSync(marker),false);
      writeFileSync(join(root,name),inputs[name]);
    }
  } finally {rmSync(root,{recursive:true,force:true});}
});
