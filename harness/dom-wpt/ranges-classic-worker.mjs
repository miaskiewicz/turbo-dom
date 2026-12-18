import {nativeClassicScripts,splitNativeClassicAssertions,NATIVE_CLASSIC_ASSERTION_MODEL,NATIVE_CLASSIC_ASSERTION_SHA256} from './native-classic-assertion-proof.mjs';
import {canonicalClassicScripts} from './native-classic-canonical-proof.mjs';
import {nativeAssertionData} from './native-assertion-delivery.mjs';
import {NEXT50_RANGE_CLASSIC_BLOBS} from './cohorts/next50-ranges.mjs';
// Run pinned synchronous WPT scripts in one native V8 global.
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve, sep } from 'node:path';
import { tmpdir } from 'node:os';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { documentScripts } from './browser-env-document.mjs';
import { assertSynchronousSource, gitBlobHash, UnsupportedGeneratedTest } from './generated-window.mjs';
import { RANGE_CLASSIC_CASES, CLASSIC_ADAPTED_CASES, NATIVE_DEFERRED_TAIL_CASES, NATIVE_DEFERRED_TAIL_MODEL } from './cohorts/range-classic.mjs';
import { NATIVE_CLASSIC_BLOBS } from './native-classic-pins.mjs';
import { isReviewedHelper } from './cohorts/opaque-unsupported-helper.mjs';

export function checkNativeClassicBlob(item, bytes) {
  if (!Object.hasOwn(NATIVE_CLASSIC_BLOBS, item) || gitBlobHash(bytes.toString('utf8')) !== NATIVE_CLASSIC_BLOBS[item]) {
    throw new UnsupportedGeneratedTest('unreviewed classic resource bytes');
  }
}
export function nativeClassicPlan(rootArg, file) {
  if (!RANGE_CLASSIC_CASES.includes(file)) throw new UnsupportedGeneratedTest('unreviewed fixture');
  const root = realpathSync(rootArg), resources = {};
  const read = item => {
    const path = realpathSync(resolve(root, item));
    if (!path.startsWith(root + sep)) throw new Error('resource outside WPT root');
    const bytes = readFileSync(path);
    checkNativeClassicBlob(item, bytes);
    resources[item] = createHash('sha256').update(bytes).digest('hex');
    return bytes.toString('utf8');
  };
  const html = read(file), scripts = [];
  for (const {source, inline} of documentScripts(html)) {
    const item = !source ? null : source.startsWith('/') ? source.slice(1) : join(dirname(file), source);
    const script = item ? read(item) : inline;
    if (item === 'resources/testharnessreport.js') continue;
    if (source !== '/resources/testharness.js' && !isReviewedHelper(file, html, item, script)) {
      assertSynchronousSource(script);
      if (/\bdocument\.(?:write|writeln|currentScript)\b|\b(?:requestAnimationFrame|onerror|unhandledrejection)\b/.test(script)) throw new UnsupportedGeneratedTest('unsupported parser, timing or global error behavior');
    }
    scripts.push(script);
  }
  const deferredTail = NATIVE_DEFERRED_TAIL_CASES.includes(file);
  if (deferredTail && (!html.endsWith('</script>\n') ||
      JSON.stringify(Object.keys(resources).sort()) !== JSON.stringify([file, 'dom/common.js', 'resources/testharness.js', 'resources/testharnessreport.js'].sort()))) {
    throw new UnsupportedGeneratedTest('unreviewed deferred-tail fixture shape');
  }
  return {file, html, scripts, resources, canonicalAssertion:Object.hasOwn(NEXT50_RANGE_CLASSIC_BLOBS,file), ...(deferredTail ? {deferredTail:NATIVE_DEFERRED_TAIL_MODEL} : {})};
}
// Exact pinned fixtures with bounded extra time under load.
export function nativeClassicBudget(file) {
  // First-admission mutation grids use their pinned WPT long timeout.
  if(file==='dom/ranges/Range-mutations-dataChange.html' || file==='dom/ranges/Range-mutations-replaceData.html')return 60000;
  if (file === 'dom/ranges/Range-mutations-deleteData.html') return 55000;
  return file === 'dom/ranges/Range-mutations-appendData.html' || file === 'dom/ranges/Range-mutations-insertData.html' ? 30000 : 12000;
}
export function runClassicProbe(plan, executable) {
  const dir = mkdtempSync(join(tmpdir(), 'turbo-dom-wpt-classic-'));
  try {
    const probe = join(dir, 'scripts.json'), document = join(dir, 'fixture.html');
    let scripts=nativeClassicScripts(plan.scripts);
    if(plan.canonicalAssertion)scripts=canonicalClassicScripts(scripts);
    writeFileSync(probe, JSON.stringify(scripts)); writeFileSync(document, plan.html);
    const run = spawnSync(executable, [probe, document, ...(plan.deferredTail ? ['--stage-range-origin', 'http://wpt.test/'+plan.file] : []), ...(plan.canonicalAssertion ? ['--canonical-assertions'] : [])], {encoding:'utf8', timeout:nativeClassicBudget(plan.file), maxBuffer:8 * 1024 * 1024});
    if (run.error?.code === 'ETIMEDOUT') return {file:plan.file,resources:plan.resources,outcome:'timeout',reason:'native probe timed out',results:[],complete:null};
    if (run.error || run.status !== 0) return {file:plan.file,resources:plan.resources,outcome:'harness-error',reason:run.error?.message || run.stderr || `exit ${run.status}`,results:[],complete:null};
    const parsed=JSON.parse(run.stdout);
    const data = plan.canonicalAssertion?nativeAssertionData(parsed):parsed;
    const proof=splitNativeClassicAssertions(data.results);
    if (plan.deferredTail && data.outcome !== 'harness-error' && (data.classicParserTail !== NATIVE_DEFERRED_TAIL_MODEL || data.classicOrigin !== 'http://wpt.test/'+plan.file)) {
      return {file:plan.file,resources:plan.resources,outcome:'harness-error',reason:'missing deferred-tail proof',results:[],partialResults:proof.fixture,hostAssertionResults:proof.assertions,complete:null};
    }
    if(data.outcome==='harness-error') {
      const partial=splitNativeClassicAssertions(data.partialResults);
      return {...data,results:proof.fixture,partialResults:partial.fixture,hostAssertionResults:[...proof.assertions,...partial.assertions],file:plan.file,resources:plan.resources,host:run.stderr.trim(),classicHost:{model:'preparsed-document-output-suppressed'}};
    }
    if(!proof.valid)return {file:plan.file,resources:plan.resources,host:run.stderr.trim(),outcome:'harness-error',reason:'native classic assertion failure delivery unverified',results:proof.fixture,hostAssertionResults:proof.assertions,complete:null};
    return {...data,results:proof.fixture,file:plan.file,resources:plan.resources,host:run.stderr.trim(),...(CLASSIC_ADAPTED_CASES.includes(plan.file) ? {classicHost:{model:'preparsed-document-output-suppressed',assertion:NATIVE_CLASSIC_ASSERTION_MODEL,assertionSourceSha256:NATIVE_CLASSIC_ASSERTION_SHA256,assertionResults:proof.assertions,...(data.classicParserTail === NATIVE_DEFERRED_TAIL_MODEL ? {parserTail:NATIVE_DEFERRED_TAIL_MODEL,origin:data.classicOrigin} : {})}} : {})};
  } finally { rmSync(dir, {recursive:true, force:true}); }
}
function cli([root, file, executable]) {
  if (!root || !file || !executable) throw new Error('usage: ranges-classic-worker WPT_ROOT SOURCE CLASSIC_PROBE');
  try { process.stdout.write(JSON.stringify(runClassicProbe(nativeClassicPlan(root, file), executable))); }
  catch (error) {
    if (!(error instanceof UnsupportedGeneratedTest)) throw error;
    process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:error.message,results:[],complete:null}));
  }
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) cli(process.argv.slice(2));
