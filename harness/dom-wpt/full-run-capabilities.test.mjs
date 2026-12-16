import {test} from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {mkdtempSync,writeFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {getObservableSupport,getCollectionHostSupport} from './npm-conformance-runtime.mjs';
import {CONFORMANCE_ENV,CHROME_VERSION_ENV} from './conformance-mode.mjs';
const script=new URL('./full-run-capabilities.mjs',import.meta.url),factory=new URL('./npm-conformance-runtime.mjs',import.meta.url);
const qualified=getObservableSupport().available&&getCollectionHostSupport().available;
function execute(extra=[],override={}) {
 const env={...process.env};
 for(const name of Object.keys(env))if(name.startsWith('TURBO_DOM_')||['NODE_OPTIONS','NODE_PATH'].includes(name))delete env[name];
 const source=`const previous=process.env[${JSON.stringify(CONFORMANCE_ENV)}];try {await import(${JSON.stringify(script.href)});} catch(error) {if(process.env[${JSON.stringify(CONFORMANCE_ENV)}]!==previous)throw Error('capability mode leaked');throw error;} if(process.env[${JSON.stringify(CONFORMANCE_ENV)}]!==previous)throw Error('capability mode leaked');`;
 const child=spawnSync(process.execPath,[...extra,'--input-type=module','-e',source],{env:{...env,...override},encoding:'utf8',timeout:15000,stdio:['ignore','pipe','pipe','pipe']});
 return {...child,trace:child.output[3]?.trim().split('\n').filter(Boolean).map(row=>JSON.parse(row))??[]};
}

test('qualified default capabilities use trusted factories and restore each mode',{skip:qualified?false:'matching genuine native Promise and collection hosts unavailable'},()=>{
 const child=execute();assert.equal(child.status,0,child.stderr);
 const result=JSON.parse(child.stdout);assert.deepEqual(result.rows.map(row=>[row.mode,row.piAccepted,row.defaultObservable,row.genuineNativeCollection]),[['chrome-158',false,true,true],['spec',true,true,true]]);
 const pi=child.trace.filter(row=>row.stage==='dom-conformance');
 assert.deepEqual(pi.map(row=>[row.mode,row.accepted]),[['chrome-158',false],['spec',true],['chrome-158',false],['spec',true]]);
 assert.equal(child.trace.filter(row=>row.stage==='collection-backend'&&row.accepted===true).length,2);
});

test('qualified capability defaults reject ambient mode and backend overrides',()=>{
 for(const name of [CONFORMANCE_ENV,CHROME_VERSION_ENV,'TURBO_DOM_WPT_COLLECTION_BACKEND']) {
  const child=execute([],{[name]:name===CHROME_VERSION_ENV?'158':'spec'});
  assert.notEqual(child.status,0);assert.equal(child.stdout,'');
  assert.match(child.stderr,new RegExp('qualified defaults reject '+name+' override'));
  assert.deepEqual(child.trace,[]);
 }
});

test('capability controls cannot bypass a failing trusted factory',()=>{
 const dir=mkdtempSync(join(tmpdir(),'capability-factory-control-'));
 try {
  const loader=join(dir,'control.mjs');
  writeFileSync(loader,`export async function load(url,context,nextLoad){const result=await nextLoad(url,context);if(url===${JSON.stringify(factory.href)}){const source=Buffer.from(result.source).toString('utf8'),needle='export function createEnvironment(html, options) {';if(source.split(needle).length!==2)throw Error('trusted factory control seam changed');return {...result,source:source.replace(needle,needle+"throw Error('trusted capability factory control reached');")};}return result;}`);
  const child=execute(['--no-warnings','--loader',pathToFileURL(loader).href]);
  assert.notEqual(child.status,0);assert.equal(child.stdout,'');
  assert.match(child.stderr,/trusted capability factory control reached/);
  assert.doesNotMatch(child.stderr,/capability mode leaked/);assert.deepEqual(child.trace,[]);
 } finally {rmSync(dir,{recursive:true,force:true});}
});
