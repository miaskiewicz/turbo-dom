// Compare the native semantic probe with a source-bound Chrome oracle.
import { createHash } from 'node:crypto';
import { readFileSync, realpathSync } from 'node:fs';
import { isDeepStrictEqual } from 'node:util';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export function compareNativeCases(native, oracle) {
  if(native?.schema!==1 || native.suite!=='native-tree-dom-html' || !Array.isArray(native.cases) || !Array.isArray(oracle?.cases)) throw Error('Invalid native or Chrome observations');
  if(!Array.isArray(oracle.unavailable) || oracle.unavailable.length) throw Error('Chrome oracle is incomplete');
  const controls=new Map();
  for(const row of oracle.cases){if(!row.id || controls.has(row.id))throw Error('Duplicate or unnamed Chrome case');controls.set(row.id,row);}
  const seen=new Set(),cases=[];
  for(const row of native.cases){
    if(!row.id || seen.has(row.id))throw Error('Duplicate or unnamed native case');seen.add(row.id);
    const control=controls.get(row.id);if(!control)throw Error(`Missing Chrome case ${row.id}`);controls.delete(row.id);
    let classification;
    if(control.status!=='ok') classification='oracle-error';
    else if(row.status==='panic') classification='native-panic';
    else if(!Object.hasOwn(row,'actual')) classification='native-missing';
    else classification=isDeepStrictEqual(row.actual,control.actual)?'match':'mismatch';
    cases.push({id:row.id,spec:row.spec,classification,nativeStatus:row.status,nativeActual:row.actual ?? null,chromeStatus:control.status,chromeActual:control.actual ?? null,chromeError:control.error ?? null,nativeExpected:row.expected,declaredExpectedMatchesChrome:control.status==='ok'&&isDeepStrictEqual(row.expected,control.actual)});
  }
  if(controls.size)throw Error(`Missing native cases: ${[...controls.keys()].join(', ')}`);
  return {schema:1,suite:'native-tree-dom-html-chrome-comparison',cases,mismatches:cases.filter(c=>c.classification!=='match').length,expectationDisagreements:cases.filter(c=>!c.declaredExpectedMatchesChrome).length,unsupported:native.unsupported ?? []};
}

export function validateOracle(oracle,{chromeVersion,executableSha256,sourceSha256,collectorSha256,nativeProbeSha256}) {
  const expected={chromeVersion,chromeExecutableSha256:executableSha256,sourceSha256,collectorSha256,nativeProbeSha256};
  if(oracle?.schema!==1 || oracle.suite!=='native-tree-dom-html')throw Error('Invalid Chrome oracle schema');
  for(const [key,value] of Object.entries(expected))if(oracle[key]!==value)throw Error(`Chrome oracle ${key} does not match local pin or source`);
}

if(process.argv[1] && fileURLToPath(import.meta.url)===realpathSync(process.argv[1])){
  const args=process.argv.slice(2), option=name=>{const i=args.indexOf(name);return i<0?undefined:args[i+1];};
  const nativePath=option('--native'),oraclePath=option('--oracle');
  if(!nativePath||!oraclePath)throw Error('Usage: node compare-native-core-chrome.mjs --native NATIVE_JSON --oracle CHROME_JSON');
  const here=dirname(fileURLToPath(import.meta.url)),root=resolve(here,'../../..');
  const hash=path=>createHash('sha256').update(readFileSync(path)).digest('hex');
  const pin=JSON.parse(readFileSync(join(root,'scripts/agent/chrome-oracle-pin.json'),'utf8'));
  const native=JSON.parse(readFileSync(nativePath,'utf8')),oracle=JSON.parse(readFileSync(oraclePath,'utf8'));
  validateOracle(oracle,{chromeVersion:pin.version,executableSha256:pin.executable_sha256,sourceSha256:hash(join(here,'native-core-chrome-probe.js')),collectorSha256:hash(join(here,'collect-native-core-chrome.mjs')),nativeProbeSha256:hash(join(root,'crates/turbo-dom/examples/dom_native_conformance.rs'))});
  const result=compareNativeCases(native,oracle);process.stdout.write(JSON.stringify(result,null,2)+'\n');
  if(result.mismatches || result.expectationDisagreements)process.exitCode=1;
}
