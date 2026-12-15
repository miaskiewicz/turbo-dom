import { createHash } from 'node:crypto';
import { readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { isDeepStrictEqual } from 'node:util';
import { resultOutcome } from './result-status.mjs';

const CHROME = '61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97';
const EMPTY_DIFF = 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855';
const sha = bytes => createHash('sha256').update(bytes).digest('hex');

// Derive exact signatures; two failing statuses are not a behavior oracle.
export function extractSignatures(candidateBytes, chromeBytes, registry, extractorSha256) {
  const candidate=JSON.parse(candidateBytes), chrome=JSON.parse(chromeBytes);
  if (candidate.engine !== 'browserEnv' || chrome.engine !== 'chrome' || candidate.scope !== 'dom' || chrome.scope !== 'dom' || candidate.revision !== chrome.revision ||
      chrome.binaryHashes?.chrome !== CHROME || !/^[0-9a-f]{40}$/.test(candidate.implementation ?? '') ||
      candidate.sourceState?.dirty !== false || candidate.sourceState?.trackedDiffSha256 !== EMPTY_DIFF ||
      candidate.buildClaim?.sourceCommit !== candidate.implementation || candidate.buildClaim?.trackedDiffSha256 !== EMPTY_DIFF ||
      !/^[0-9a-f]{64}$/.test(candidate.binaryHashes?.documentProbe ?? '')) throw new Error('incompatible reports');
  const controls=[];
  for (const entry of registry.records.filter(row=>row.candidateProbe)) {
    const t=entry.test;
    const a=candidate.reports.filter(row=>row.variant===t.variant), b=chrome.reports.filter(row=>row.variant===t.variant);
    if (a.length!==1 || b.length!==1 || a[0].file!==t.source || b[0].file!==t.source ||
        candidate.revision!==t.revision || a[0].outcome!=='complete' || b[0].outcome!=='complete' ||
        resultOutcome(a[0])!=='complete' || resultOutcome(b[0])!=='complete' || b[0].browserVersion!=='158.0.8127.88' ||
        !isDeepStrictEqual(a[0].resources,b[0].resources) || a[0].resources?.[t.source]!==t.sourceSha256 ||
        !Object.values(a[0].resources).every(value=>/^[0-9a-f]{64}$/.test(value))) throw new Error(`resource or host mismatch: ${entry.id}`);
    const ca=a[0].results.filter(result=>result.name===t.subtest), cb=b[0].results.filter(result=>result.name===t.subtest);
    if (ca.length!==1 || cb.length!==1 || ca[0].status!==1 || cb[0].status!==1 ||
        typeof ca[0].message!=='string' || !ca[0].message || typeof cb[0].message!=='string' || !cb[0].message) throw new Error(`ambiguous failure: ${entry.id}`);
    controls.push({id:entry.id,test:t,resources:a[0].resources,candidateMessage:ca[0].message,chromeMessage:cb[0].message});
  }
  return {schema:1,revision:candidate.revision,candidateEngine:candidate.engine,candidateImplementation:candidate.implementation,
    candidateDocumentProbeSha256:candidate.binaryHashes.documentProbe,candidateReportSha256:sha(candidateBytes),chromeReportSha256:sha(chromeBytes),
    chromeVersion:'158.0.8127.88',chromeExecutableSha256:CHROME,
    extractor:{path:'harness/dom-wpt/extract-deviation-signatures.mjs',sha256:extractorSha256},
    note:'Derived from the frozen WPT reports; candidate binary-to-source identity remains a caller-supplied claim.',controls};
}

function cli(args) {
  if (args.length!==3) throw new Error('Usage: extract-deviation-signatures.mjs candidate.json chrome.json output.json');
  const registry=JSON.parse(readFileSync(new URL('./deviations.json',import.meta.url),'utf8'));
  const artifact=extractSignatures(readFileSync(args[0]),readFileSync(args[1]),registry,sha(readFileSync(fileURLToPath(import.meta.url))));
  writeFileSync(args[2],JSON.stringify(artifact,null,2)+'\n',{flag:'wx'});
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) cli(process.argv.slice(2));
