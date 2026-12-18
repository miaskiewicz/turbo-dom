import {nativeAssertionData} from './native-assertion-delivery.mjs';
import { COLLECTION_ITERABLE_SOURCE, COLLECTION_PROOF_EVIDENCE, validCollectionResources, guardCollectionScript } from './collection-iteration-proof.mjs';
import { makeDocumentProbe } from './nodes-document-worker.mjs';
import { REMOVED_IMAGE_SOURCE, removedImageSource } from './cohorts/inert-image-node.mjs';
import { snapshotResources } from './resource-snapshot.mjs';
// Run a reviewed synchronous WPT HTML fixture with its authored DOM installed.
// This parses the whole document before scripts: parser-time-sensitive tests need
// another adapter and must not be sent here.
import { mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { makeGeneratedProbe } from './browser-env-generated.mjs';
import { XPATH_DOCUMENT_CASES } from './cohorts/xpath-document.mjs';
import { OPAQUE_BROWSER_ENV_CASES, OPAQUE_HEADLESS_OUTPUT_CASES } from './cohorts/opaque-range-document.mjs';

// Manually reviewed: testharness loads before authored DOM, and all test scripts
// execute after that DOM. No fixture requires parser-time script effects.
export const DOCUMENT_CASES = Object.freeze([
  REMOVED_IMAGE_SOURCE,
  ...XPATH_DOCUMENT_CASES,
  ...OPAQUE_BROWSER_ENV_CASES,
  'domxpath/evaluate-non-node-set-result-type.html',
  'domxpath/evaluator-different-document.tentative.html',
  'domxpath/expression-different-document.tentative.html',
  'domxpath/fn-id.html',
  'domxpath/fn-lang.html',
  'domxpath/fns-name-related.html',
  'domxpath/lexical-structure.html',
  'domxpath/node-sets.html',
  'domxpath/predicates.html',
  'domxpath/xpathevaluatorbase-creatensresolver.html',
  'css/selectors/has-matches-to-uninserted-elements.html',
  'css/selectors/query/query-is.html',
  'css/selectors/query/query-where.html',
  'css/selectors/nth-child-large-negative-b-no-overflow.html',
  'css/selectors/class-prefix-selector-queryselector.tentative.html',
  'dom/ranges/Range-stringifier.html',
  'dom/ranges/StaticRange-constructor.html',
  'dom/collections/HTMLCollection-iterator.html',
  'dom/collections/HTMLCollection-supported-property-indices.html',
  'dom/collections/HTMLCollection-as-prototype.html',
  'dom/collections/HTMLCollection-delete.html',
  'dom/collections/HTMLCollection-empty-name.html',
  'dom/collections/HTMLCollection-own-props.html',
  'dom/collections/HTMLCollection-live-item-removal.html',
  'dom/collections/HTMLCollection-supported-property-names.html',
  'dom/collections/domstringmap-supported-property-names.html',
  'dom/collections/namednodemap-supported-property-names.html',
  'dom/traversal/TreeWalker-currentNode.html',
  'dom/ranges/Range-intersectsNode-shadow.html',
  'dom/ranges/Range-constructor.html',
  'dom/ranges/Range-detach.html',
  'dom/ranges/Range-attributes.html',
  'dom/ranges/Range-commonAncestorContainer-2.html',
  'dom/ranges/Range-comparePoint-2.html',
  'dom/ranges/Range-intersectsNode-binding.html',
  'dom/ranges/Range-adopt-test.html',
  'dom/ranges/Range-attribute-nodes.html',
  'dom/ranges/Range-mutations-normalize.html',
  'dom/collections/HTMLCollection-own-props.html',
]);

export function documentScripts(html, harnessIndex = 0) {
  const result = [];
  for (const [, attrs, inline] of html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script\s*>/gi)) {
    // A classic JavaScript MIME type has the same scheduling as an untyped
    // script. Other type values and scheduling attributes stay unsupported.
    const classic = attrs.replace(/(?:^|\s)type\s*=\s*(?:"text\/javascript"|'text\/javascript'|text\/javascript)(?=\s|$)/ig, ' ');
    if (/\b(?:async|defer|type|nomodule)\b/i.test(classic)) throw new Error('unsupported script scheduling or type');
    const match = /\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i.exec(attrs);
    const source = match ? match[1] ?? match[2] ?? match[3] : null;
    if (source && (/^(?:[a-z]+:|\/\/)/i.test(source) || source.includes('?') || source.includes('#'))) throw new Error('unsupported script origin or query');
    result.push({ source, inline });
  }
  if (result[harnessIndex]?.source !== '/resources/testharness.js') throw new Error('testharness must be first');
  return result;
}
export function documentProbeResult(run, file, resources) {
  if (run.error?.code === 'ETIMEDOUT') return {file, resources, outcome:'timeout', reason:'native document probe timed out', results:[], complete:null};
  if (run.error || run.status !== 0) throw new Error(run.error?.message || run.stderr || `exit ${run.status}`);
  return {file, host:run.stderr.trim(), resources, ...nativeAssertionData(JSON.parse(run.stdout))};
}

function cli([rootArg, file, executable, expectedArg]) {
  if (!rootArg || !file || !executable) throw new Error('missing argument');
  if (!DOCUMENT_CASES.includes(file)) { process.stdout.write(JSON.stringify({ file, outcome: 'unsupported', reason: 'HTML fixture has not been reviewed', results: [] })); return; }
  let snapshot;
  try { snapshot = snapshotResources(rootArg, file, JSON.parse(expectedArg)); }
  catch (error) {
    process.stdout.write(JSON.stringify({file,outcome:'harness-error',reason:`resource snapshot: ${error.message}`,resourceMismatch:true,observedResources:error.observedResources ?? {},resources:error.observedResources ?? {},results:[],complete:null}));
    return;
  }
  const {frozen,observed} = snapshot;
  if (file===COLLECTION_ITERABLE_SOURCE && !validCollectionResources(observed)) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'HTMLCollection fixture or harness changed',results:[],complete:null,resources:observed})); return; }
  const bytes = frozen.get('/'+file);
  if (file === REMOVED_IMAGE_SOURCE && !removedImageSource(file,bytes)) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'unreviewed inert image fixture',results:[]})); return; }
  const html = bytes.toString('utf8');
  const scripts = [];
  for (const { source, inline } of documentScripts(html)) {
    if (source === '/resources/testharnessreport.js') continue;
    if (!source) {
      try { scripts.push(file===COLLECTION_ITERABLE_SOURCE ? guardCollectionScript(inline) : inline); }
      catch(error) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:error.message,results:[],complete:null,resources:observed})); return; }
      continue;
    }
    const item = source.startsWith('/') ? source.slice(1) : join(dirname(file), source);
    const bytes = frozen.get('/'+item);
    if (!bytes) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'script absent from preflight resource closure',results:[]})); return; }
    scripts.push(bytes.toString('utf8'));
  }
  const dir = mkdtempSync(join(tmpdir(), 'turbo-dom-wpt-document-'));
  try {
    const probeFile = join(dir, 'probe.js'), htmlFile = join(dir, 'fixture.html');
    writeFileSync(probeFile, file===COLLECTION_ITERABLE_SOURCE ? makeDocumentProbe(scripts, false, 0, false, false, false, false, false, false, false, true) : makeGeneratedProbe(scripts, { output: !OPAQUE_HEADLESS_OUTPUT_CASES.includes(file) }));
    writeFileSync(htmlFile, html);
    const run = spawnSync(executable, [probeFile, htmlFile], { encoding: 'utf8', timeout: 12000, maxBuffer: 8 * 1024 * 1024 });
    const result = documentProbeResult(run, file, observed);
    if (file===COLLECTION_ITERABLE_SOURCE && result.outcome === undefined) { result.windowHost=COLLECTION_PROOF_EVIDENCE; result.outputSuppressed=true; }
    if (file === REMOVED_IMAGE_SOURCE && result.outcome !== 'timeout') result.windowHost = {model:'inert-image-document',imageHost:'unavailable'};
    process.stdout.write(JSON.stringify(result));
  } finally { rmSync(dir, { recursive: true, force: true }); }
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) cli(process.argv.slice(2));
