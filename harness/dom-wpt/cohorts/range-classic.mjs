import {CLASSIC_ASSERTION_MODEL,validClassicAssertionRows} from '../npm-classic-assertion-proof.mjs';
import {NEXT50_RANGE_CLASSIC_BLOBS} from './next50-ranges.mjs';
import {validNativeClassicAssertion} from '../native-classic-assertion-proof.mjs';
import {TOKEN_COVERAGE_SOURCE, TOKEN_COVERAGE_MODEL} from '../tokenlist-coverage-proof.mjs';
import {NPM_TEXTCONTENT} from './npm-textcontent.mjs';
import { isPiOutputSource } from '../pi-output-proof.mjs';
import { CLONE_NODE_SOURCE } from './npm-clonenode.mjs';
import { ACTIVE_SOURCE } from './active-default.mjs';
import { XML_CONTAINS_SOURCE } from './npm-xml.mjs';
import { TAKE_RECORDS } from './observer-authored-async.mjs';
import { NPM_CLASSLIST } from './npm-classlist.mjs';
import { NPM_REPLACECHILD } from './npm-replacechild.mjs';
import { CREATE_DOCUMENT, CREATE_HTML_DOCUMENT } from './create-document.mjs';
import { NPM_INSERTBEFORE } from './npm-insertbefore.mjs';
import { NPM_CHILDNODES } from './npm-childnodes.mjs';
import { NPM_DOCUMENT_CONSTRUCTOR } from './npm-document-constructor.mjs';
import { NPM_TREEWALKER } from './npm-treewalker.mjs';
import { NPM_CASE } from './npm-case.mjs';
import { SOURCE as SHADOW_QUERY_SOURCE } from '../range-shadow-query.mjs';
import { SOURCE as OPAQUE_UNSUPPORTED_SOURCE } from './opaque-unsupported-helper.mjs';

export const CLASSIC_NPM_BLOBS = Object.freeze({
  ...NEXT50_RANGE_CLASSIC_BLOBS,
  'dom/nodes/Node-contains.html': 'c44f072b11ff083218322e74ef427c766f8f8ed5',
  'dom/nodes/Node-properties.html': '5fc2c65a8fe718266fba727314729352f3d694cf',
  'dom/nodes/Node-compareDocumentPosition.html': '158eb4d8641718fb6b82919609311fe5febf222d',
  'dom/traversal/NodeIterator-removal.html': '4649811dbe1815775ef5a866bc9249cd0dca0972',
  'dom/traversal/NodeIterator.html': 'fb81676cc5bb1094ee52148f949316fa7285d3fe',
  'dom/traversal/TreeWalker.html': '093c78144708842d842a71b9dbd1f6af98ce3901',
  'dom/ranges/Range-collapse.html': '141dbdf610cf75383ee86ab86475ae9230f00493',
  'dom/ranges/Range-cloneRange.html': '6c736df29f04006585193f935d92ba140c958281',
  'dom/ranges/Range-commonAncestorContainer.html': '7882ccc31fe4cfb57a1ef13562f2fd0c28269f82',
  'dom/ranges/Range-compareBoundaryPoints.html': '9d150ae0ab895599b7aca34c53ee6eb99c71a3b1',
  'dom/ranges/Range-comparePoint.html': 'e18ac95c4ca42d5651c824efe5a7622cff7e4ae7',
  'dom/ranges/Range-intersectsNode.html': '97e10f6f0d893fb8ded1067c83c2b0b4262f796a',
  'dom/ranges/Range-isPointInRange.html': '80db97e844cafc49d83aeca3f12134e9db0cd15f',
  'dom/ranges/Range-set.html': '694fc607497381cd042fbd9ec4cabc6811de6d32',
  'dom/ranges/Range-mutations-appendData.html': '1d4879d57c1ac39dd2050f13c5461eaf2f0e4b44',
  'dom/ranges/Range-mutations-deleteData.html': '5f2b852f5b154add6aaea88e99ab0aa7fe879a48',
  'dom/ranges/Range-mutations-insertData.html': 'fca533d5031caffaea10e959cdc44b97e9c0fe72',
  'dom/ranges/Range-mutations-replaceData.html': '55ddb146ea29c68c8c08c61ac8d8e49a64bca9e7',
  'dom/ranges/Range-mutations-appendChild.html': '5b5b5a55df849c1bb7dcec7b68e31282e0cc0ebd',
  'dom/ranges/Range-mutations-insertBefore.html': 'c71b239547c006fa7b39cd7c2c48348cb896e39f',
  'dom/ranges/Range-mutations-removeChild.html': 'a8d23812530a9da99a1dcaaff8de5d64f3640f39',
  'dom/ranges/Range-mutations-replaceChild.html': 'a4ef0c365e647b3627366ba77bcaae771cc79e65',
  'dom/ranges/Range-mutations-splitText.html': 'fbb4c8d9b6d77fcfcfa02b690fb10337e22aba02',
});
export const CLASSIC_NPM_CASES = Object.freeze(Object.keys(CLASSIC_NPM_BLOBS));

export function expectsClassicHost(engine, source) {
  return engine === 'browserEnv' ? (source === TOKEN_COVERAGE_SOURCE || isPiOutputSource(source) || source === CLONE_NODE_SOURCE || source === NPM_CLASSLIST || source === XML_CONTAINS_SOURCE || source === ACTIVE_SOURCE || source === SHADOW_QUERY_SOURCE || CLASSIC_ADAPTED_CASES.includes(source) || source === NPM_CASE || source === CREATE_DOCUMENT || source === CREATE_HTML_DOCUMENT || source === 'dom/events/Event-subclasses-constructors.html' || source === 'dom/events/Event-dispatch-order-at-target.html') : engine === 'npm' && (Object.hasOwn(CLASSIC_NPM_BLOBS, source) || source === SHADOW_QUERY_SOURCE || source === NPM_TEXTCONTENT || source === NPM_CASE || source === NPM_TREEWALKER || source === NPM_CHILDNODES || source === NPM_INSERTBEFORE || source === NPM_CLASSLIST || source === NPM_REPLACECHILD || source === NPM_DOCUMENT_CONSTRUCTOR || source === CREATE_DOCUMENT || source === CREATE_HTML_DOCUMENT || source === TAKE_RECORDS);
}

// Reviewed synchronous authored-document Range and traversal cases using pinned helpers.
// This helper needs true classic-script globals and cannot run in indirect eval.
export const RANGE_CLASSIC_CASES = Object.freeze([
  ...Object.keys(NEXT50_RANGE_CLASSIC_BLOBS).filter(path => path !== 'dom/ranges/Range-mutations-replaceData.html'),
  'dom/nodes/Node-contains.html',
  'dom/nodes/Node-properties.html',
  'dom/nodes/Node-compareDocumentPosition.html',
  OPAQUE_UNSUPPORTED_SOURCE,
  'dom/traversal/NodeIterator-removal.html',
  'dom/traversal/NodeIterator.html',
  'dom/traversal/TreeWalker.html',
  'dom/ranges/Range-collapse.html',
  'dom/ranges/Range-cloneRange.html',
  'dom/ranges/Range-commonAncestorContainer.html',
  'dom/ranges/Range-compareBoundaryPoints.html',
  'dom/ranges/Range-comparePoint.html',
  'dom/ranges/Range-intersectsNode.html',
  'dom/ranges/Range-isPointInRange.html',
  'dom/ranges/Range-set.html',

  'dom/ranges/Range-mutations-appendData.html',
  'dom/ranges/Range-mutations-deleteData.html',
  'dom/ranges/Range-mutations-insertData.html',
  'dom/ranges/Range-mutations-replaceData.html',
  'dom/ranges/Range-mutations-appendChild.html',
  'dom/ranges/Range-mutations-insertBefore.html',
  'dom/ranges/Range-mutations-removeChild.html',
  'dom/ranges/Range-mutations-replaceChild.html',
  'dom/ranges/Range-mutations-splitText.html',


]);
const NPM_ONLY_CASES = new Set([]);
export const CASES = Object.freeze(RANGE_CLASSIC_CASES.map(path => Object.freeze({
  path,
  support: Object.freeze({ npm:Object.hasOwn(CLASSIC_NPM_BLOBS, path) ? 'reviewed' : 'unreviewed', browserEnv:NPM_ONLY_CASES.has(path) ? 'unreviewed' : 'reviewed', chrome:'reviewed' }),
  reason:'Synchronous DOM fixture with common.js; needs separate classic scripts and does not test global error delivery.',
})));

export const NATIVE_DEFERRED_TAIL_MODEL = 'staged-range-origin-v4';
export const NATIVE_DEFERRED_TAIL_CASES = Object.freeze([
  'dom/ranges/Range-selectNode.html',
  'dom/ranges/Range-set.html',
  'dom/ranges/Range-compareBoundaryPoints.html',
  'dom/ranges/Range-isPointInRange.html',
  'dom/ranges/Range-comparePoint.html',
  'dom/ranges/Range-intersectsNode.html',
]);

// Native suppresses harness output and parses the full fixture before scripts.
// common.js includes document-rooted ranges and nodes, so host DOM matters.
export const CLASSIC_ADAPTED_CASES = RANGE_CLASSIC_CASES;
export const NPM_RANGE_TAIL_SOURCE='dom/ranges/Range-selectNode.html';
export const NPM_RANGE_TAIL_MODEL='staged-range-final-lf-v1';
export function validClassicEvidence(host, source, engine) {
  // Old npm takeRecords runs skipped parser-script microtask checkpoints.
  if (engine === 'npm' && source === TAKE_RECORDS) return host?.model === 'preparsed-document-output-suppressed' && host?.scriptCheckpoint === 'node-drained-between-classic-scripts' && host?.brokenObserver === 'detected';
  if (host?.model !== 'preparsed-document-output-suppressed') return false;
  if(engine==='npm' && Object.hasOwn(CLASSIC_NPM_BLOBS,source)) return host.assertion===CLASSIC_ASSERTION_MODEL && validClassicAssertionRows(host.assertionResults) && (source!==NPM_RANGE_TAIL_SOURCE || host.parserTail===NPM_RANGE_TAIL_MODEL);
  if (engine === 'browserEnv' && NATIVE_DEFERRED_TAIL_CASES.includes(source) && (host.parserTail !== NATIVE_DEFERRED_TAIL_MODEL || host.origin !== 'http://wpt.test/'+source)) return false;
  if(engine==='browserEnv' && RANGE_CLASSIC_CASES.includes(source))return validNativeClassicAssertion(host);
  if (engine === 'browserEnv' && source === TOKEN_COVERAGE_SOURCE) return host.assertion === TOKEN_COVERAGE_MODEL;
  if (engine === 'browserEnv' && isPiOutputSource(source)) return host.assertion === 'captured-pi-failure';
  if (engine === 'browserEnv' && source === XML_CONTAINS_SOURCE) return host.contextualFragment === 'present';
  if (engine === 'browserEnv' && source === ACTIVE_SOURCE) return host.focusHost === 'not-probed' && host.inputHost === 'no-activation';
  if (engine === 'browserEnv' && source === 'dom/events/Event-dispatch-order-at-target.html')
    return host.messageChannelProvider === 'native-paired-ports' && (['unsupported','arraybuffer-only'].includes(host.transfer) || (host.transfer === 'arraybuffer-and-guarded-ports' && (host.queuedCrossRealm === 'unsupported' || (host.queuedCrossRealm === 'not-probed' && ['unsupported','not-probed'].includes(host.queuedTransferredPorts))))) && host.queueBudget === 'post-serialization';
  return true;
}
