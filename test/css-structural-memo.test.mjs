import { loadNativeCss } from './opt-in-helpers/native.mjs';
import assert from 'node:assert/strict';
import test from 'node:test';
import { createEnvironment } from './opt-in-helpers/runtime.mjs';
import { createEnvironment as rawCreateEnvironment } from '../src/runtime/index.mjs';
import { createDefaultCssCapture } from '../src/runtime/css-default-capture.mjs';
import { createDefaultCssProfile } from '../src/runtime/css-default-profile.mjs';
import { createDefaultSharedCssAdapter } from '../src/runtime/css-shared-adapter.mjs';

// E1 cross-version structural memo. The whole risk is a WRONG reuse serving stale
// computed styles. Every test below compares the memo's answer against the
// authoritative FRESH rust resolve (a second adapter with an empty memo over the
// same DOM) and, for the properties both backends canonicalize identically, against
// the js backend oracle. A HIT is proven by zero backend crossings; a forced MISS by
// at least one. The fixture's `.card:nth-child(2n)` rule gives the two cards distinct
// colours, so a wrong per-record index would swap them and every deepEqual would fail.

const STYLE =
  '<style>' +
  '.card{color:#112233;font-size:14px}' +
  '.card.alt{color:#223344}' +
  '.card .title{font-weight:bold;color:navy;font-size:16px}' +
  '.card:nth-child(2n){color:#333333}' +
  '.card p{line-height:1.4;color:#444444}' +
  '[data-x="1"]{display:block}' +
  '</style>';
const GRID =
  '<div class="grid">' +
  '<div class="card" data-x="1"><h2 class="title">A</h2><p>b</p></div>' +
  '<div class="card alt"><h2 class="title">C</h2><p>d</p></div>' +
  '</div>';
const HTML = STYLE + '<div id="host">' + GRID + '</div>';

// Every computed property, both backends rust (memo vs fresh rust must match on ALL).
const ALL = ['color', 'font-size', 'font-weight', 'background-color', 'display', 'line-height'];
// Properties both backends serialise identically (font-weight 700 vs bold and
// line-height 19.6px vs 1.4 are a documented backend divergence, not a memo bug).
const ORACLE = ['color', 'font-size', 'background-color', 'display'];

function countingBackend() {
  const native = loadNativeCss();
  const crossings = [];
  class Counting {
    constructor(request) {
      this.compiled = new native.CompiledStylesV1(request);
    }
    metadata() {
      return this.compiled.metadata();
    }
    dispose() {
      this.compiled.dispose();
    }
    prepare(request) {
      const prepared = this.compiled.prepare(request);
      return {
        metadata: () => prepared.metadata(),
        dispose: () => prepared.dispose(),
        // Exposing only resolveBatch (not storeMatchingV1/resolveMatchingV1) forces
        // every crossing through this counter, like css-default-profile-performance.
        resolveBatch(request) {
          crossings.push(JSON.parse(request).targets.length);
          return prepared.resolveBatch(request);
        },
      };
    }
  }
  return { backend: { ...native, CompiledStylesV1: Counting }, crossings, native };
}

function buildAdapter(state) {
  const policy = JSON.parse(state.native.cssRuntimePolicyV1());
  const profile = createDefaultCssProfile({
    backend: state.backend,
    capture: createDefaultCssCapture(),
    readWindowContext: () => ({
      hostPlatform: 'other',
      width: state.width,
      height: 768,
      devicePixelRatio: 1,
      mediaType: 'screen',
    }),
    resourcePolicy: {
      preferences: () => policy.preferences,
      environment: () => policy.environment,
      snapshot: () => policy.snapshot,
      selectorFacts: () => policy.selectorFacts,
      scene: () => policy.scene,
      composition: () => policy.composition,
      adapter: Object.fromEntries(Object.entries(policy.adapter).map(([name, value]) => [name, () => value])),
      fonts: policy.fonts,
    },
  });
  return createDefaultSharedCssAdapter(profile, true, true);
}

function makeFixture({ width = 1024 } = {}) {
  const base = countingBackend();
  const state = { ...base, width };
  return { adapter: buildAdapter(state), crossings: state.crossings, state };
}

function readVia(getStyle, el, props) {
  const style = getStyle(el);
  return props.map((prop) => style.getPropertyValue(prop));
}

function snapshot(getStyle, doc, props, selector = '#host *') {
  return [...doc.querySelectorAll(selector)].map((el) => readVia(getStyle, el, props));
}

function freshTruth(doc, props, selector = '#host *') {
  // A brand-new adapter has an empty memo, so its reads are the authoritative
  // cold rust resolve of the document's CURRENT state.
  const fresh = makeFixture();
  const result = snapshot((el) => fresh.adapter.get(el), doc, props, selector);
  fresh.adapter.dispose();
  return result;
}

function jsOracle(html, props, mutate, selector = '#host *') {
  const env = rawCreateEnvironment(html, { cssBackend: 'js' });
  if (mutate) mutate(env.document);
  return snapshot((el) => env.window.getComputedStyle(el), env.document, props, selector);
}

test('E1: identical re-render HITS and serves values byte-identical to a cold rust resolve and the js oracle', () => {
  const fx = makeFixture();
  const { document } = createEnvironment(HTML);
  const cold = snapshot((el) => fx.adapter.get(el), document, ALL);
  assert.ok(fx.crossings.length >= 1, 'cold render must resolve across the backend');

  // Re-render the SAME structure with brand-new element objects (a fresh DOM version).
  document.getElementById('host').innerHTML = GRID;
  fx.crossings.length = 0;
  const hot = snapshot((el) => fx.adapter.get(el), document, ALL);

  assert.deepEqual(hot, cold, 'memo HIT values must equal the cold resolve');
  assert.equal(fx.crossings.length, 0, 're-render must be served entirely from the memo (no crossing)');
  assert.deepEqual(snapshot((el) => fx.adapter.get(el), document, ORACLE), jsOracle(HTML, ORACLE));
  fx.adapter.dispose();
});

test('E1: a pseudo-element read is never memoised and stays correct across re-renders', () => {
  // bulkArmed is false for a pseudo read, so structuralEntry returns undefined and the
  // factory takes the ordinary (un-memoised) resolve path — the memo must not touch it.
  const html = '<style>.card::before{content:"x";color:#010203}.card{color:#112233}</style><div id="host"><div class="card">y</div></div>';
  const fx = makeFixture();
  const { document } = createEnvironment(html);
  const card = document.querySelector('.card');
  const before = fx.adapter.get(card, '::before').color;
  assert.equal(before, 'rgb(1, 2, 3)');
  // The element read of the same card is still memoised and correct on re-render.
  assert.equal(fx.adapter.get(card).color, 'rgb(17, 34, 51)');
  document.getElementById('host').innerHTML = document.getElementById('host').innerHTML;
  assert.equal(fx.adapter.get(document.querySelector('.card'), '::before').color, before);
  fx.adapter.dispose();
});

test('E1: repeated identical re-renders keep hitting and stay correct across many versions', () => {
  const fx = makeFixture();
  const { document } = createEnvironment(HTML);
  const expected = snapshot((el) => fx.adapter.get(el), document, ALL);
  for (let block = 0; block < 5; block++) {
    document.getElementById('host').innerHTML = GRID;
    fx.crossings.length = 0;
    assert.deepEqual(snapshot((el) => fx.adapter.get(el), document, ALL), expected);
    assert.equal(fx.crossings.length, 0, `block ${block} must be a memo HIT`);
  }
  fx.adapter.dispose();
});

// Each MISS case: warm the memo on the base structure, apply a style-affecting edit,
// then prove the next read (a) issues a fresh crossing (a genuine miss) and (b) matches
// the authoritative fresh rust resolve of the mutated DOM and the js oracle.
function missCase(label, html, mutate, { selector = '#host *', oracleHtml } = {}) {
  test(`E1 MISS: ${label} forces a fresh resolve with correct values`, () => {
    const fx = makeFixture();
    const env = createEnvironment(html);
    const { document } = env;
    // Warm the memo on the original structure.
    snapshot((el) => fx.adapter.get(el), document, ALL);
    // A clean identical re-render would HIT; the mutation below must defeat that.
    document.getElementById('host').innerHTML = document.getElementById('host').innerHTML;
    snapshot((el) => fx.adapter.get(el), document, ALL);

    mutate(document);
    fx.crossings.length = 0;
    const got = snapshot((el) => fx.adapter.get(el), document, ALL, selector);
    assert.ok(fx.crossings.length >= 1, 'mutation must force a fresh backend resolve (memo miss)');
    assert.deepEqual(got, freshTruth(document, ALL, selector), 'miss values must equal a fresh cold rust resolve');
    assert.deepEqual(
      snapshot((el) => fx.adapter.get(el), document, ORACLE, selector),
      jsOracle(oracleHtml ?? html, ORACLE, mutate, selector),
    );
    fx.adapter.dispose();
  });
}

missCase('adding an element', HTML, (doc) => {
  const card = doc.createElement('div');
  card.className = 'card';
  card.innerHTML = '<h2 class="title">E</h2><p>f</p>';
  doc.querySelector('.grid').appendChild(card);
});

missCase('removing an element', HTML, (doc) => {
  doc.querySelector('.grid').removeChild(doc.querySelector('.card.alt'));
});

missCase('changing a class', HTML, (doc) => {
  doc.querySelector('.card').className = 'card alt';
});

missCase('changing a selector-matched attribute', HTML, (doc) => {
  doc.querySelector('.card').removeAttribute('data-x');
});

missCase('reordering siblings (nth-child)', HTML, (doc) => {
  const grid = doc.querySelector('.grid');
  grid.insertBefore(grid.children[1], grid.children[0]);
});

missCase('changing an inline style', HTML, (doc) => {
  doc.querySelector('.card .title').setAttribute('style', 'color: rgb(1, 2, 3)');
});

missCase('editing the stylesheet', HTML, (doc) => {
  doc.querySelector('style').textContent =
    '.card{color:#010203;font-size:14px}.card .title{font-weight:bold;color:navy;font-size:16px}.card p{line-height:1.4;color:#444444}';
});

test('E1 MISS: toggling checkbox state forces a fresh resolve with correct values', () => {
  const html = '<style>input:checked{display:none}input{display:inline-block}</style><div id="host"><input type="checkbox"></div>';
  const fx = makeFixture();
  const { document } = createEnvironment(html);
  snapshot((el) => fx.adapter.get(el), document, ALL);
  document.getElementById('host').innerHTML = document.getElementById('host').innerHTML;
  snapshot((el) => fx.adapter.get(el), document, ALL);
  const input = document.querySelector('input');
  assert.equal(fx.adapter.get(input).display, 'inline-block');

  input.checked = true;
  fx.crossings.length = 0;
  const got = fx.adapter.get(input).display;
  assert.ok(fx.crossings.length >= 1, 'a :checked state change must force a fresh resolve');
  assert.equal(got, 'none');
  assert.equal(got, freshTruth(document, ['display'], 'input')[0][0]);
  fx.adapter.dispose();
});

test('E1: environmentKey partitions the memo by viewport (no cross-width reuse)', () => {
  // A viewport change moves environmentKey, which is part of the memo key, so the
  // width-1024 rows must NOT be reused at width 640 — the read must re-resolve. An
  // identical re-render at the NEW width then hits the width-specific entry.
  const html = STYLE + '<div id="host">' + GRID + '</div>';
  const fx = makeFixture({ width: 1024 });
  const { document } = createEnvironment(html);
  const wide = snapshot((el) => fx.adapter.get(el), document, ALL);

  fx.state.width = 640;
  fx.crossings.length = 0;
  const narrow = snapshot((el) => fx.adapter.get(el), document, ALL);
  assert.ok(fx.crossings.length >= 1, 'a viewport change must force a fresh resolve (memo partitioned by env)');
  assert.deepEqual(narrow, wide, 'these properties are viewport-independent, so the values still match');

  document.getElementById('host').innerHTML = GRID;
  fx.crossings.length = 0;
  assert.deepEqual(snapshot((el) => fx.adapter.get(el), document, ALL), wide);
  assert.equal(fx.crossings.length, 0, 'identical re-render at the new viewport hits the env-specific entry');
  fx.adapter.dispose();
});
