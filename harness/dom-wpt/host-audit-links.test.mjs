import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gunzipSync} from 'node:zlib';
import {dirname, isAbsolute, relative, resolve, sep} from 'node:path';
import {fileURLToPath} from 'node:url';

const repo=resolve(fileURLToPath(new URL('../..',import.meta.url)));
const dir=resolve(repo,'docs/evidence/dom-conformance-v0.8.11/host-certification');
const ledgerPath=resolve(repo,'harness/dom-wpt/fixtures/historical/host-certification/first-run-variant-ledger-7c1e.json');
const ledgerSha256='9c7f348ff38a53d849c891aac9b6b55a678c929133ee47ec29dbb71021a2d017';
const archivePath=resolve(repo,'evidence/retired-markdown/dom-conformance-v0.8.11.json.gz');
const archiveSha256='d56e0862bde33a88a596f313e0fa1f5d5115391495cc51f5fbd2a8163c81e383';
const digest=bytes=>createHash('sha256').update(bytes).digest('hex');
function decodeArchive(bytes){
 assert.equal(digest(bytes),archiveSha256,'retired summary archive changed');
 const archive=JSON.parse(gunzipSync(bytes));
 assert.equal(archive.liveInstructions,false);
 return archive;
}
function archivedSummary(archive,target){
 const name=relative(repo,target).split(sep).join('/');
 if(!Object.hasOwn(archive.files,name))return false;
 const entry=archive.files[name];
 return entry.bytes===Buffer.byteLength(entry.text)&&digest(entry.text)===entry.sha256;
}

test('linked partial host audit summaries retain exact archived evidence',()=>{
 const archive=decodeArchive(readFileSync(archivePath));
 const ledgerBytes=readFileSync(ledgerPath);assert.equal(digest(ledgerBytes),ledgerSha256);
 const ledger=JSON.parse(ledgerBytes);
 assert.equal(ledger.variants.length,401);
 let references=0;
 for(const variant of ledger.variants){
  if(!variant.auditEvidence)continue;
  const path=variant.auditEvidence.split(' ')[0];
  assert.ok(path.endsWith('/README.md')&&!isAbsolute(path),variant.source);
  const target=resolve(dir,path);
  assert.ok(target.startsWith(dir+sep)&&dirname(target)!==dir,`${variant.source}: ${path}`);
  assert.ok(archivedSummary(archive,target),`${variant.source}: ${path}`);
  references++;
 }
 assert.equal(references,162);
});

test('retired host summaries reject tampering and missing entries',()=>{
 const bytes=readFileSync(archivePath),changed=Buffer.from(bytes);changed[changed.length-1]^=1;
 assert.throws(()=>decodeArchive(changed),/archive changed/);
 const archive=decodeArchive(bytes),target=resolve(dir,'adoption-four/README.md');
 assert.equal(archivedSummary(archive,target),true);
 const name=relative(repo,target).split(sep).join('/');
 const missing=structuredClone(archive);delete missing.files[name];assert.equal(archivedSummary(missing,target),false);
 const altered=structuredClone(archive);altered.files[name].text+='changed';assert.equal(archivedSummary(altered,target),false);
});
