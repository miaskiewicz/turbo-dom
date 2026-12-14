import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,mkdtempSync,mkdirSync,writeFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {dirname,join} from 'node:path';
import {spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {fileURLToPath} from 'node:url';
import {NPM_TEXTCONTENT,validNpmTextContent} from './cohorts/npm-textcontent.mjs';

test('npm textContent requires exact fixture and harness closure', {skip:!process.env.WPT_ROOT},()=>{
 const names=[NPM_TEXTCONTENT,'resources/testharness.js','resources/testharnessreport.js'], originals=Object.fromEntries(names.map(name=>[name,readFileSync(join(process.env.WPT_ROOT,name))]));
 const digest=bytes=>createHash('sha256').update(bytes).digest('hex'),good=Object.fromEntries(names.map(name=>[name,digest(originals[name])]));
 assert.equal(validNpmTextContent(NPM_TEXTCONTENT,good),true);assert.equal(validNpmTextContent('dom/other.html',{}),true);
 assert.equal(validNpmTextContent(NPM_TEXTCONTENT,{...good,extra:'0'.repeat(64)}),false);const missing={...good};delete missing['resources/testharnessreport.js'];assert.equal(validNpmTextContent(NPM_TEXTCONTENT,missing),false);
 const root=mkdtempSync(join(tmpdir(),'wpt-textcontent-tamper-'));
 try {for(const changed of names){const hashes={};for(const name of names){const bytes=name===changed?Buffer.concat([originals[name],Buffer.from(' ')]):originals[name];mkdirSync(dirname(join(root,name)),{recursive:true});writeFileSync(join(root,name),bytes);hashes[name]=digest(bytes);}
  assert.equal(validNpmTextContent(NPM_TEXTCONTENT,hashes),false);
  const run=spawnSync(process.execPath,[fileURLToPath(new URL('./worker.mjs',import.meta.url)),root,NPM_TEXTCONTENT,JSON.stringify(hashes)],{encoding:'utf8',timeout:12000});assert.notEqual(run.status,0);assert.match(run.stderr,/unreviewed textContent fixture or harness bytes/);
 }} finally {rmSync(root,{recursive:true,force:true});}
});
