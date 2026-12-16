// Reviewed current-standard/WPT conflicts. Raw observations never change.
import {readFileSync} from 'node:fs';
import {resolve,sep,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {createHash} from 'node:crypto';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'../..');
const manifestPath='harness/dom-wpt/strict-expected-failures.json';
const digest=value=>createHash('sha256').update(value).digest('hex');
const hash=/^[a-f0-9]{64}$/;
const key=(variant,name)=>JSON.stringify([variant,name]);
export const STRICT_EXPECTATIONS_SHA256="49fb02f64a42e03531928da92304c0ad8b4d97070acbccba532796455a0d3fcc";
export function loadStrictExpectedFailures(base=root) {
  const bytes=readFileSync(resolve(base,manifestPath));
  if(digest(bytes)!==STRICT_EXPECTATIONS_SHA256) throw Error('strict expectation manifest hash mismatch');
  const manifest=JSON.parse(bytes);
  if(manifest.schemaVersion!==1 || manifest.id!=='strict-current-standard-e4262470-v1' || manifest.revision!=='e4262470e942d456c363f674c6b5eec749845aca' || manifest.mode!=='spec' || JSON.stringify(manifest.engines)!=='["npm","browserEnv"]' || !Array.isArray(manifest.variants) || !manifest.variants.length) throw Error('invalid strict expectation manifest');
  for(const [path,sha]of Object.entries(manifest.evidence)) {
    const absolute=resolve(base,path);
    if(!absolute.startsWith(resolve(base)+sep)||!hash.test(sha)||digest(readFileSync(absolute))!==sha) throw Error('stale strict expectation evidence: '+path);
  }
  if(!Object.keys(manifest.evidence).length) throw Error('missing strict expectation evidence');
  const counts={},seen=new Set();
  for(const variant of manifest.variants) {
    if(typeof variant.file!=='string' || !variant.file.startsWith('dom/') || typeof variant.variant!=='string' || !variant.variant.startsWith('/'+variant.file) || !Number.isSafeInteger(variant.subtests) || variant.subtests<1 || !hash.test(variant.subtestNamesSha256) || !Object.keys(variant.resources).length || !Array.isArray(variant.entries) || !variant.entries.length || variant.entries.length>variant.subtests) throw Error('invalid strict expectation variant');
    for(const sha of Object.values(variant.resources)) if(!hash.test(sha)) throw Error('invalid strict source hash');
    for(const entry of variant.entries) {
      if(typeof entry.name!=='string' || entry.expectedStatus!==1 || !hash.test(entry.messageSha256) || !Object.hasOwn(manifest.reasons,entry.reason) || seen.has(key(variant.variant,entry.name))) throw Error('invalid or duplicate strict expectation');
      seen.add(key(variant.variant,entry.name));counts[entry.reason]=(counts[entry.reason]??0)+1;
    }
  }
  if(Object.keys(counts).length!==Object.keys(manifest.reasons).length) throw Error('strict reason count mismatch');
  for(const [id,value]of Object.entries(manifest.reasons)) if(counts[id]!==value.count)throw Error('strict reason count mismatch');
  return manifest;
}
function sameResources(left,right) {
  return left && Object.keys(left).length===Object.keys(right).length && Object.entries(right).every(([name,sha])=>left[name]===sha);
}
export function classifyStrictExpectedFailures(candidate,variantOutcomes) {
  const manifest=loadStrictExpectedFailures();
  const counts={rawFail:0,expectedFailures:0,unexpectedFailures:0,unexpectedPasses:0,expectedCases:0,unverifiedCases:0,otherNonPass:0};
  const cases=[];
  for(const row of candidate.reports) for(const test of row.results??[]) {
    if(test.status===1)counts.rawFail++;
    else if(test.status!==0)counts.otherNonPass++;
  }
  const applicable=candidate.domConformance===manifest.mode && manifest.engines.includes(candidate.engine);
  if(applicable) for(const expected of manifest.variants) {
    const matches=candidate.reports.filter(row=>row.variant===expected.variant || row.file===expected.file);
    if(!matches.length)continue;
    if(matches.length!==1)throw Error('duplicate strict expected variant');
    const row=matches[0];
    if(candidate.revision!==manifest.revision || row.file!==expected.file || row.variant!==expected.variant || row.domConformance!==manifest.mode || !sameResources(row.resources,expected.resources)) throw Error('stale strict expected variant identity/source/mode');
    const names=(row.results??[]).map(test=>test.name);
    if(names.length!==expected.subtests || new Set(names).size!==names.length || digest(JSON.stringify(names.sort()))!==expected.subtestNamesSha256) throw Error('missing or changed strict expected subtests');
    const tests=new Map(row.results.map(test=>[test.name,test]));
    const verified=variantOutcomes.find(value=>value.variant===row.variant)?.outcome==='complete';
    for(const entry of expected.entries) {
      const test=tests.get(entry.name);counts.expectedCases++;
      let classification='UNEXPECTED FAIL',reason='unexpected status or failure message';
      if(!verified) {classification='UNVERIFIED';counts.unverifiedCases++;reason='adapter completion/evidence is unverified';}
      else if(test.status===0) {classification='XPASS';reason='reviewed expected failure now passes';counts.unexpectedPasses++;}
      else if(test.status===entry.expectedStatus && typeof test.message==='string' && digest(test.message)===entry.messageSha256) {classification='EXPECTED FAIL';reason=entry.reason;counts.expectedFailures++;}
      cases.push({variant:row.variant,name:entry.name,classification,reason,expectedStatus:entry.expectedStatus,actualStatus:test.status,reviewReason:entry.reason});
    }
  }
  counts.unexpectedFailures=counts.rawFail-counts.expectedFailures;
  return {manifest:manifest.id,manifestSha256:STRICT_EXPECTATIONS_SHA256,applicable,counts,accepted:counts.unexpectedFailures===0&&counts.unexpectedPasses===0&&counts.unverifiedCases===0&&counts.otherNonPass===0,cases};
}
export function strictSubtestClassifications(subtests,expectations) {
  const cases=new Map(expectations.cases.map(row=>[key(row.variant,row.name),row]));
  return subtests.map(row=>({...row,classification:cases.get(key(row.variant,row.name))?.classification ?? (row.status===1?'UNEXPECTED FAIL':row.status===0?'PASS':row.outcome.toUpperCase())}));
}
