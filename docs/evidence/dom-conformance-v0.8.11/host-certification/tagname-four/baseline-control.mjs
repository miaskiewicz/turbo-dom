import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {join} from 'node:path';
const root='/private/tmp/turbo-dom-wpt-checkout', worker='/Users/grzegorz/.codex/worktrees/authored-host-audit/turbo-dom/harness/dom-wpt/worker.mjs';
const known={'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa','resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae','dom/nodes/Document-Element-getElementsByTagName.js':'bcf19a14d16b659f5aeedd55186c55f96229b6b89f7481160181da2c9dfe7f86','dom/nodes/Document-getElementsByTagName.html':'9cc85092bc4aec79682cf1d6f0a9e69e514ceae0560629b0d9ef1987056f628d','dom/nodes/Element-getElementsByTagName.html':'f125249e2175b9092e475e6d493431b91c5ade30c29b49244cd7cf215a91a13a'};
for(const [f,h] of Object.entries(known))if(createHash('sha256').update(readFileSync(join(root,f))).digest('hex')!==h)throw Error('resource changed: '+f);
const out={};for(const kind of ['Document','Element']){const f=`dom/nodes/${kind}-getElementsByTagName.html`,resources=Object.fromEntries(Object.entries(known).filter(([k])=>!k.endsWith('getElementsByTagName.html')||k===f));const r=spawnSync(process.execPath,[worker,root,f,JSON.stringify(resources)],{encoding:'utf8',timeout:20000});if(r.status!==0)throw Error(r.stderr);const x=JSON.parse(r.stdout);out[kind]={rows:x.results.map(row=>[row.name,row.status]),complete:x.complete,outcome:x.outcome};}console.log(JSON.stringify(out,null,2));
