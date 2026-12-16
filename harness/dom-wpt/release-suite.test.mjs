import {test} from 'node:test';
import assert from 'node:assert/strict';
import {cpSync,mkdtempSync,readFileSync,rmSync,symlinkSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {loadReleaseSuite,verifyReleaseWpt,SUITE_DIRECTORY} from './release-suite.mjs';
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
function changedSuite(change,{repin=false}={}) {
 const directory=mkdtempSync(join(tmpdir(),'dom-release-suite-'));
 try {
  cpSync(SUITE_DIRECTORY,directory,{recursive:true});
  change(directory);
  if(repin) {
   const path=join(directory,'suite.json'),metadata=JSON.parse(readFileSync(path));
   for(const name of Object.keys(metadata.files)) {const bytes=readFileSync(join(directory,name));metadata.files[name]={bytes:bytes.length,sha256:sha(bytes)};}
   writeFileSync(path,JSON.stringify(metadata));
  }
  return loadReleaseSuite(directory);
 } finally {rmSync(directory,{recursive:true,force:true});}
}
function changeJson(directory,name,change) {
 const path=join(directory,name),value=JSON.parse(readFileSync(path));change(value);writeFileSync(path,JSON.stringify(value));
}
test('release suite keeps the selected 401 within the official 833 variants',()=>{
 const {metadata,selection,resources}=loadReleaseSuite();
 assert.equal(metadata.officialDomVariants,833);assert.equal(selection.count,401);
 assert.equal(Object.keys(resources).length,455);
 assert.ok(selection.variants.some(row=>row.url.endsWith('?mode=open')));
 assert.ok(selection.variants.some(row=>row.url.endsWith('?mode=closed')));
 assert.match(readFileSync(join(SUITE_DIRECTORY,'WPT-LICENSE.md'),'utf8'),/Copyright © web-platform-tests contributors/);
});
test('changed input bytes fail before any WPT work',()=>{
 for(const name of ['selection.json','resources.json','WPT-LICENSE.md'])
  assert.throws(()=>changedSuite(dir=>writeFileSync(join(dir,name),readFileSync(join(dir,name))+' ')),/suite size/);
});
test('selection semantics reject duplicate and unknown routes despite repinned files',()=>{
 for(const mutate of [rows=>rows[1]={...rows[0]},rows=>rows[0].url+='?foreign'])
  assert.throws(()=>changedSuite(dir=>changeJson(dir,'selection.json',value=>mutate(value.variants)),{repin:true}),/invalid frozen WPT selection/);
});
test('resource registry rejects missing source pins, traversal and invalid digests',()=>{
 const {selection}=loadReleaseSuite();
 assert.throws(()=>changedSuite(dir=>changeJson(dir,'resources.json',value=>delete value[selection.variants[0].source]),{repin:true}),/missing source pin/);
 assert.throws(()=>changedSuite(dir=>changeJson(dir,'resources.json',value=>{const key=Object.keys(value)[0],digest=value[key];delete value[key];value['../foreign']=digest;}),{repin:true}),/missing source pin|unsafe resource path/);
 assert.throws(()=>changedSuite(dir=>changeJson(dir,'resources.json',value=>value[Object.keys(value)[0]]='not a digest'),{repin:true}),/resource digest/);
});
test('release controller has a built-in selection and preserves explicit override',()=>{
 const script=new URL('./full-run-controller.py',import.meta.url);
 const help=spawnSync('python3',[script.pathname,'--help'],{encoding:'utf8'});
 assert.equal(help.status,0,help.stderr);assert.match(help.stdout,/\[--frozen-selection FROZEN_SELECTION\]/);
 assert.match(readFileSync(script,'utf8'),/release-suite\.mjs/);
});
test('actual pinned WPT inputs pass; source tampering is rejected',{skip:!process.env.WPT_ROOT},()=>{
 const suite=loadReleaseSuite(),root=process.env.WPT_ROOT;
 assert.equal(verifyReleaseWpt(root).variants,401);
 const resources={...suite.resources},name=Object.keys(resources)[0];resources[name]='0'.repeat(64);
 assert.throws(()=>verifyReleaseWpt(root,{...suite,resources}),/WPT resource hash/);
});

test('historical test fixtures stay byte-exact without reading docs',()=>{
 const base=new URL('./fixtures/historical/',import.meta.url),manifest=JSON.parse(readFileSync(new URL('manifest.json',base)));
 assert.equal(manifest.schema,1);assert.equal(Object.keys(manifest.files).length,26);
 for(const [name,pin] of Object.entries(manifest.files)) {
  const bytes=readFileSync(new URL(name,base));assert.equal(bytes.length,pin.bytes,name);assert.equal(sha(bytes),pin.sha256,name);
 }
});

test('CLI runs through a symlink entry instead of silently returning success',()=>{
 const directory=mkdtempSync(join(tmpdir(),'dom-suite-entry-'));
 try {
  const entry=join(directory,'entry.mjs');symlinkSync(new URL('./release-suite.mjs',import.meta.url),entry);
  const run=spawnSync(process.execPath,[entry,'--help'],{encoding:'utf8'});
  assert.equal(run.status,0,run.stderr);assert.match(run.stdout,/Usage: npm run conformance:dom:check/);
 } finally {rmSync(directory,{recursive:true,force:true});}
});
test('standalone suite check needs no docs, old proof or npm dependencies',{skip:!process.env.WPT_ROOT},()=>{
 const directory=mkdtempSync(join(tmpdir(),'dom-suite-standalone-'));
 try {
  for(const name of ['release-suite.mjs','common-selection.mjs','official-manifest.mjs','official-dom-manifest.json'])
   cpSync(new URL(name,import.meta.url),join(directory,name));
  cpSync(new URL('./suites',import.meta.url),join(directory,'suites'),{recursive:true});
  const run=spawnSync(process.execPath,[join(directory,'release-suite.mjs'),'--wpt',process.env.WPT_ROOT],{encoding:'utf8'});
  assert.equal(run.status,0,run.stderr);const result=JSON.parse(run.stdout);
  assert.equal(result.variants,401);assert.equal(result.resources,455);assert.match(result.scope,/no tests executed/);
 } finally {rmSync(directory,{recursive:true,force:true});}
});
