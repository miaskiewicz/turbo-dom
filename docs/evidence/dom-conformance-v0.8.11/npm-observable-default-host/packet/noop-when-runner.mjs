import fs from 'node:fs';import cp from 'node:child_process';import crypto from 'node:crypto';
const input=JSON.parse(fs.readFileSync('/private/tmp/npm-observable-default-host-c0dd77e96-v1/reports.json'));
const reports=[];for(const mode of ['chrome-158','spec']){
const row=input.find(r=>r.mode===mode&&r.file.endsWith('observable-map.any.js')),witness='/private/tmp/observable-default-noop-when-'+mode+'-v1.jsonl';
const args=['--import','/private/tmp/observable-default-noop-when-preload-v1.mjs',...row.command.slice(1)];
const p=cp.spawnSync(row.command[0],args,{env:{...process.env,TURBO_DOM_WPT_CONFORMANCE:mode,OBSERVABLE_SCOPE_WITNESS:witness},stdio:['ignore','pipe','pipe','pipe'],encoding:'utf8',timeout:15000});
reports.push({mode,command:[row.command[0],...args],exit:p.status,stderr:p.stderr,attestation:p.output[3],observed:JSON.parse(p.stdout),witness:fs.readFileSync(witness,'utf8').trim().split('\n').map(JSON.parse)});
}
const report={sourceCommit:'c0dd77e96',fault:'actual scoped EventTarget.prototype.when returns a real inert Observable; original source unchanged',preloadSha256:crypto.createHash('sha256').update(fs.readFileSync('/private/tmp/observable-default-noop-when-preload-v1.mjs')).digest('hex'),reports};fs.writeFileSync('/private/tmp/observable-default-noop-when-controls-v1.json',JSON.stringify(report,null,2));
console.log(JSON.stringify(reports.map(r=>({mode:r.mode,observed:r.observed,witness:r.witness})),null,2));if(reports.some(r=>r.observed.reason!=='Observable listener proof failed'||!r.witness.some(w=>w.stage==='fault-call'&&w.branded&&w.type==='same-realm')||!r.witness.some(w=>w.stage==='fault-installed'&&w.actualScopedPrototype===true)))process.exitCode=1;
