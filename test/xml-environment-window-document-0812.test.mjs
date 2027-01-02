// Regression guard for #702 release-PR baseline promotion fix.
//
// createXmlEnvironment(xml, {contentType}) returns {window, document, ...}
// where `document` is the parsed XMLDocument. Downstream callers (such as
// harness/dom-wpt/per-url-runner.mjs buildContext) build a sandbox by reading
// every key from `env.globalKeys` off `env.window`, so `env.window.document`
// MUST reference the same parsed XMLDocument — otherwise sandbox.document is
// the empty HTML seed doc and tests that do `document.getElementById(...)`
// see null, failing with "Cannot use 'in' operator to search for X in null"
// on `assert_true("prop" in el)`.
//
// Baseline rows fixed here: dom-nodes-documenttype-literal-xhtml,
// dom-nodes-element-childelement-null-svg, -childelementcount-svg,
// -childelementcount-nochild-svg, -firstelementchild-entity-xhtml,
// dom-nodes-processinginstruction-literal-2-xhtml (12 lane entries).

import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createXmlEnvironment} from '../src/runtime/index.mjs';

const SVG_SRC = '<svg xmlns="http://www.w3.org/2000/svg">'
  + '<text id="parentEl"><tspan/><tspan/><tspan/></text>'
  + '</svg>';
const XHTML_SRC = '<?xml version="1.0"?>'
  + '<html xmlns="http://www.w3.org/1999/xhtml"><head><title>t</title></head>'
  + '<body><div id="root"><p/><p/></div></body></html>';

test('createXmlEnvironment: env.document is the parsed XMLDocument with documentElement', () => {
  const env = createXmlEnvironment(SVG_SRC, {contentType: 'image/svg+xml'});
  assert.ok(env.document, 'env.document should not be null');
  assert.ok(env.document.documentElement, 'env.document.documentElement should not be null');
  assert.equal(env.document.documentElement.localName, 'svg');
  assert.equal(env.document.documentElement.namespaceURI, 'http://www.w3.org/2000/svg');
});

test('createXmlEnvironment: env.window.document identity equals env.document (SVG)', () => {
  const env = createXmlEnvironment(SVG_SRC, {contentType: 'image/svg+xml'});
  assert.equal(env.window.document, env.document,
    'env.window.document must be the parsed XMLDocument, not the HTML seed doc');
  assert.ok(env.window.document.documentElement,
    'env.window.document.documentElement must be non-null');
});

test('createXmlEnvironment: env.window.document identity equals env.document (XHTML)', () => {
  const env = createXmlEnvironment(XHTML_SRC, {contentType: 'application/xhtml+xml'});
  assert.equal(env.window.document, env.document);
  assert.ok(env.window.document.documentElement);
  assert.equal(env.window.document.documentElement.localName, 'html');
});

test('createXmlEnvironment: env.globalKeys-driven sandbox copy sees the XML document', () => {
  // Mirrors harness/dom-wpt/per-url-runner.mjs buildContext(): build a plain
  // bag of keys off env.window and verify .document.getElementById works.
  const env = createXmlEnvironment(SVG_SRC, {contentType: 'image/svg+xml'});
  const sandbox = {};
  for (const key of env.globalKeys ?? []) {
    try { sandbox[key] = env.window[key]; } catch { /* some stubs throw */ }
  }
  assert.ok(sandbox.document, 'sandbox.document from globalKeys copy must exist');
  assert.equal(sandbox.document, env.document);
  const parentEl = sandbox.document.getElementById('parentEl');
  assert.ok(parentEl, 'getElementById on sandbox.document must find id');
  assert.ok('childElementCount' in parentEl,
    'parentEl must expose childElementCount (regression: the empty HTML seed doc returned null)');
  assert.equal(parentEl.childElementCount, 3);
});

test('createXmlEnvironment: default argument parses the fallback XML root', () => {
  // The function has a default `xml` parameter + a default options object, so
  // calling it with no arguments must still return a valid XMLDocument. This
  // locks branch coverage on the default-argument path.
  const env = createXmlEnvironment();
  assert.ok(env.document);
  assert.ok(env.document.documentElement);
  assert.equal(env.document.documentElement.localName, 'root');
  assert.equal(env.window.document, env.document);
});

test('createXmlEnvironment: xmlDoc.defaultView points at env.window', () => {
  const env = createXmlEnvironment(SVG_SRC, {contentType: 'image/svg+xml'});
  assert.equal(env.document.defaultView, env.window,
    'the XMLDocument.defaultView must be the returned window, so scripts reading document.defaultView get the same windowProxy');
});
