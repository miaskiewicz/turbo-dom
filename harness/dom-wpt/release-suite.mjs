#!/usr/bin/env node
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {execFileSync} from 'node:child_process';
import {readFileSync,realpathSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {fileURLToPath,pathToFileURL} from 'node:url';
import {WPT_REVISION,MANIFEST_SHA256,parseOfficialManifest} from './official-manifest.mjs';
import {validateFrozenSelection} from './common-selection.mjs';

export const SUITE_PREFIX=fileURLToPath(new URL('./dom-401.',import.meta.url));
// Kept for back-compat with callers that still pass a directory; a given
// directory arg is treated as the harness root and combined with the suite id.
export const SUITE_DIRECTORY=fileURLToPath(new URL('./',import.meta.url));
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const readJson=path=>JSON.parse(readFileSync(path,'utf8'));
const safePath=path=>typeof path==='string' && !path.includes('\\') && !path.startsWith('/') && path.split('/').every(part=>part!=='' && part!=='.' && part!=='..');

function suiteFile(prefix,name) { return `${prefix}${name}`; }

// Suite inputs have no dependency on a historical report or docs checkout.
export function loadReleaseSuite(prefix=SUITE_PREFIX) {
 const metadata=readJson(suiteFile(prefix,'suite.json'));
 assert.equal(metadata.schema,1,'suite schema');
 assert.equal(metadata.id,'dom-401','suite identity');
 assert.equal(metadata.wptRevision,WPT_REVISION,'suite revision');
 assert.equal(metadata.variants,401,'release cap');
 assert.equal(metadata.officialDomVariants,833,'official DOM inventory');
 for(const name of ['selection.json','resources.json','WPT-LICENSE.md']) {
  const bytes=readFileSync(suiteFile(prefix,name)),pin=metadata.files[name];
  assert.equal(bytes.length,pin?.bytes,`suite size: ${name}`);
  assert.equal(sha(bytes),pin?.sha256,`suite hash: ${name}`);
 }
 const selection=readJson(suiteFile(prefix,'selection.json')),resources=readJson(suiteFile(prefix,'resources.json'));
 validateFrozenSelection(selection,selection.variants,WPT_REVISION);
 assert.equal(selection.count,metadata.variants,'suite count');
 assert.equal(selection.selectionSha256,metadata.selectionSha256,'suite selection hash');
 const manifestBytes=readFileSync(new URL('./official-dom-manifest.json',import.meta.url));
 assert.equal(sha(manifestBytes),MANIFEST_SHA256,'official manifest hash');
 const sources=parseOfficialManifest(JSON.parse(manifestBytes)).filter(row=>row.type==='testharness' && row.path.startsWith('dom/'));
 const pairs=new Set(sources.flatMap(row=>row.variants.map(item=>JSON.stringify([row.path,item.url]))));
 assert.equal(pairs.size,metadata.officialDomVariants,'official variant count');
 for(const row of selection.variants) {
  assert.ok(pairs.has(JSON.stringify([row.source,row.url])),`unknown source/URL: ${row.source}`);
  assert.ok(Object.hasOwn(resources,row.source),`missing source pin: ${row.source}`);
 }
 assert.equal(Object.keys(resources).length,metadata.resources,'resource count');
 for(const [path,digest] of Object.entries(resources)) {
  assert.ok(safePath(path),`unsafe resource path: ${path}`);
  assert.match(digest,/^[a-f0-9]{64}$/,`resource digest: ${path}`);
 }
 return {metadata,selection,resources};
}

export function verifyReleaseWpt(root,suite=loadReleaseSuite()) {
 root=resolve(root);
 const git=(...args)=>execFileSync('git',['-C',root,...args],{encoding:'utf8'}).trim();
 assert.equal(git('rev-parse','HEAD'),WPT_REVISION,'WPT revision mismatch');
 assert.equal(git('status','--porcelain','--untracked-files=no'),'','WPT tracked changes');
 const tracked=new Set(execFileSync('git',['-C',root,'ls-files','-z','--',...Object.keys(suite.resources)],{encoding:'utf8'}).split('\0'));
 for(const [path,digest] of Object.entries(suite.resources)) {
  assert.ok(tracked.has(path),`untracked WPT resource: ${path}`);
  assert.equal(sha(readFileSync(join(root,path))),digest,`WPT resource hash: ${path}`);
 }
 assert.equal(sha(readFileSync(join(root,'LICENSE.md'))),suite.metadata.files['WPT-LICENSE.md'].sha256,'WPT license hash');
 return {suite:suite.metadata.id,wptRevision:WPT_REVISION,variants:suite.selection.count,officialDomVariants:suite.metadata.officialDomVariants,resources:Object.keys(suite.resources).length,selectionSha256:suite.selection.selectionSha256,scope:'input integrity only; no tests executed, host certification or conformance score'};
}

if(process.argv[1] && pathToFileURL(realpathSync(process.argv[1])).href===import.meta.url) {
 const args=process.argv.slice(2);
 if(args.includes('--help')) console.log('Usage: npm run conformance:dom:check -- --wpt /path/to/web-platform-tests\nChecks the pinned 401-variant input suite. No tests run.');
 else {
  assert.ok(args.length===0 || (args.length===2 && args[0]==='--wpt'),'expected --wpt PATH');
  const root=args[1] || process.env.WPT_ROOT;
  assert.ok(root,'set WPT_ROOT or pass --wpt PATH');
  console.log(JSON.stringify(verifyReleaseWpt(root),null,2));
 }
}
