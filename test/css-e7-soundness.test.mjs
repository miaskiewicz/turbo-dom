import { loadNativeCss } from './opt-in-helpers/native.mjs';
import assert from 'node:assert/strict';
import test from 'node:test';
import { createEnvironment } from './opt-in-helpers/runtime.mjs';
import { createEnvironment as rawCreateEnvironment } from '../src/runtime/index.mjs';
import { createDefaultCssCapture } from '../src/runtime/css-default-capture.mjs';
import { createDefaultCssProfile } from '../src/runtime/css-default-profile.mjs';
import { createDefaultSharedCssAdapter } from '../src/runtime/css-shared-adapter.mjs';

// E7 per-element content-signature memo. A WRONG reuse serves silently-stale computed
// style, so every assertion compares the memo's answer to the authoritative FRESH rust
// resolve (a second adapter with an empty memo over the same DOM) and, where both backends
// canonicalize identically, to the js oracle. A HIT is proven by zero backend crossings; a
// forced MISS by at least one. The whole point of E7 over E1 is PER-ELEMENT independence:
// a change to one element must miss that element (and its dependents) while unrelated
// elements keep hitting — the tests below assert both halves.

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

const ALL = ['color', 'font-size', 'font-weight', 'background-color', 'display', 'line-height'];
const ORACLE = ['color', 'font-size', 'background-color', 'display'];

function countingBackend() {
  const native = loadNativeCss();
  const crossings = [];
  class Counting {
    constructor(request) { this.compiled = new native.CompiledStylesV1(request); }
    metadata() { return this.compiled.metadata(); }
    dispose() { this.compiled.dispose(); }
    prepare(request) {
      const prepared = this.compiled.prepare(request);
      return {
        metadata: () => prepared.metadata(),
        dispose: () => prepared.dispose(),
        resolveBatch(request) { crossings.push(JSON.parse(request).targets.length); return prepared.resolveBatch(request); },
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
    readWindowContext: () => ({ hostPlatform: 'other', width: state.width, height: 768, devicePixelRatio: 1, mediaType: 'screen' }),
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

test('E7: identical re-render HITS per element, byte-identical to a cold rust resolve and js oracle', () => {
  const fx = makeFixture();
  const { document } = createEnvironment(HTML);
  const cold = snapshot((el) => fx.adapter.get(el), document, ALL);
  assert.ok(fx.crossings.length >= 1, 'cold render must resolve across the backend');

  document.getElementById('host').innerHTML = GRID; // fresh element objects, new version
  fx.crossings.length = 0;
  const hot = snapshot((el) => fx.adapter.get(el), document, ALL);
  assert.deepEqual(hot, cold, 'memo HIT values must equal the cold resolve');
  assert.equal(fx.crossings.length, 0, 're-render must be served entirely from the memo');
  assert.deepEqual(snapshot((el) => fx.adapter.get(el), document, ORACLE), jsOracle(HTML, ORACLE));
  fx.adapter.dispose();
});

test('E7: a partial change (empty sibling containers) still HITS the unaffected cards', () => {
  // The bench pattern: React unmount leaves empty containers accumulating as siblings of
  // the live grid. No selector can observe them, so the grid cards keep hitting even
  // though the document as a whole differs block to block (E1 missed every block here).
  const fx = makeFixture();
  const { document } = createEnvironment(HTML);
  const expected = snapshot((el) => fx.adapter.get(el), document, ALL, '.grid *');
  const host = document.getElementById('host');
  for (let block = 0; block < 5; block++) {
    // Keep the original grid, prepend ever more empty containers before it.
    host.innerHTML = '<div class="leftover"></div>'.repeat(block + 1) + GRID;
    fx.crossings.length = 0;
    assert.deepEqual(snapshot((el) => fx.adapter.get(el), document, ALL, '.grid *'), expected);
    assert.equal(fx.crossings.length, 0, `block ${block}: cards must HIT despite new empty sibling containers`);
  }
  fx.adapter.dispose();
});

// Per-element miss: warm on the base structure, apply a change that must defeat the memo
// for the AFFECTED element, prove a fresh crossing + values matching a fresh cold resolve
// and the js oracle.
function missCase(label, html, mutate, { selector = '#host *', oracleHtml } = {}) {
  test(`E7 MISS: ${label} forces a fresh resolve with correct values`, () => {
    const fx = makeFixture();
    const { document } = createEnvironment(html);
    snapshot((el) => fx.adapter.get(el), document, ALL);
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

missCase('changing the element\'s own class', HTML, (doc) => { doc.querySelector('.card').className = 'card alt'; });
missCase('changing a selector-matched attribute', HTML, (doc) => { doc.querySelector('.card').removeAttribute('data-x'); });
missCase('reordering siblings (nth-child)', HTML, (doc) => {
  const grid = doc.querySelector('.grid');
  grid.insertBefore(grid.children[1], grid.children[0]);
});
missCase('editing the stylesheet', HTML, (doc) => {
  doc.querySelector('style').textContent =
    '.card{color:#010203;font-size:14px}.card .title{font-weight:bold;color:navy;font-size:16px}.card p{line-height:1.4;color:#444444}';
});

test('E7 MISS: changing an ANCESTOR class invalidates the inheriting descendant', () => {
  // .title/.p inherit color from .card; a rule keyed on the card's class changes what the
  // descendants inherit, so the descendant's signature (which includes its ancestor chain)
  // must change and force a fresh resolve with the new inherited value.
  const html = '<style>.card .title{font-size:16px}.card{color:#112233}.card.hot{color:#aa0000}</style>' +
    '<div id="host"><div class="card"><h2 class="title">A</h2></div></div>';
  const fx = makeFixture();
  const { document } = createEnvironment(html);
  snapshot((el) => fx.adapter.get(el), document, ALL);
  document.getElementById('host').innerHTML = document.getElementById('host').innerHTML;
  const title0 = fx.adapter.get(document.querySelector('.title')).color;
  assert.equal(title0, 'rgb(17, 34, 51)');

  document.querySelector('.card').className = 'card hot';
  fx.crossings.length = 0;
  const title1 = fx.adapter.get(document.querySelector('.title')).color;
  assert.ok(fx.crossings.length >= 1, 'an ancestor class change must invalidate the descendant');
  assert.equal(title1, 'rgb(170, 0, 0)');
  assert.equal(title1, freshTruth(document, ['color'], '.title')[0][0]);
  fx.adapter.dispose();
});

test('E7 MISS: changing a SIBLING position (nth-child) invalidates the affected card only', () => {
  // The first card is :nth-child(2n)? no (1); inserting a sibling before it shifts both
  // cards' nth-child parity, changing which gets the :nth-child(2n) colour. Each affected
  // card must miss and resolve its new colour.
  const fx = makeFixture();
  const { document } = createEnvironment(HTML);
  snapshot((el) => fx.adapter.get(el), document, ALL);
  document.getElementById('host').innerHTML = document.getElementById('host').innerHTML;
  snapshot((el) => fx.adapter.get(el), document, ALL);

  const grid = document.querySelector('.grid');
  const extra = document.createElement('div');
  extra.className = 'card';
  extra.innerHTML = '<h2 class="title">Z</h2><p>z</p>';
  grid.insertBefore(extra, grid.firstChild);
  fx.crossings.length = 0;
  const got = snapshot((el) => fx.adapter.get(el), document, ['color'], '.card');
  assert.ok(fx.crossings.length >= 1, 'a sibling insertion must force a fresh resolve');
  assert.deepEqual(got, freshTruth(document, ['color'], '.card'));
  fx.adapter.dispose();
});

test('E7 MISS: toggling checkbox :checked state forces a fresh resolve with correct values', () => {
  const html = '<style>input:checked{display:none}input{display:inline-block}</style><div id="host"><input type="checkbox"></div>';
  const fx = makeFixture();
  const { document } = createEnvironment(html);
  snapshot((el) => fx.adapter.get(el), document, ALL);
  document.getElementById('host').innerHTML = document.getElementById('host').innerHTML;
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

test('E7: viewport change partitions the memo (environmentKey keyed)', () => {
  const fx = makeFixture({ width: 1024 });
  const { document } = createEnvironment(HTML);
  const wide = snapshot((el) => fx.adapter.get(el), document, ALL);
  fx.state.width = 640;
  fx.crossings.length = 0;
  const narrow = snapshot((el) => fx.adapter.get(el), document, ALL);
  assert.ok(fx.crossings.length >= 1, 'a viewport change must force a fresh resolve');
  assert.deepEqual(narrow, wide, 'these properties are viewport-independent, so values still match');
  document.getElementById('host').innerHTML = GRID;
  fx.crossings.length = 0;
  assert.deepEqual(snapshot((el) => fx.adapter.get(el), document, ALL), wide);
  assert.equal(fx.crossings.length, 0, 'identical re-render at the new viewport hits the env-specific entry');
  fx.adapter.dispose();
});

test('E7: an off-path feature (:has) DISABLES the memo and stays correct across re-renders', () => {
  // :has reads descendants -> unbounded -> features.bounded false -> structuralEntry
  // returns undefined -> the factory takes the un-memoised resolve path every time.
  const html = '<style>.card:has(.title){color:#010203}.card{color:#112233}</style>' +
    '<div id="host"><div class="card"><h2 class="title">A</h2></div></div>';
  const fx = makeFixture();
  const { document } = createEnvironment(html);
  const first = fx.adapter.get(document.querySelector('.card')).color;
  assert.equal(first, 'rgb(1, 2, 3)');
  document.getElementById('host').innerHTML = document.getElementById('host').innerHTML;
  fx.crossings.length = 0;
  const again = fx.adapter.get(document.querySelector('.card')).color;
  assert.ok(fx.crossings.length >= 1, ':has stylesheet must never be memoised (fresh resolve each render)');
  assert.equal(again, first);
  fx.adapter.dispose();
});

// Each of these stylesheets cannot be split into flat rules we can classify (an at-rule,
// CSS nesting, or a malformed selector), so the memo is disabled and every render resolves
// fresh — proven by a crossing on re-render and the correct value.
function disabledCase(label, html) {
  test(`E7: ${label} disables the memo (fresh resolve each render, correct)`, () => {
    const fx = makeFixture();
    const { document } = createEnvironment(html);
    const first = fx.adapter.get(document.querySelector('.card')).color;
    assert.equal(first, freshTruth(document, ['color'], '.card')[0][0], 'cold value is a correct fresh resolve');
    document.getElementById('host').innerHTML = document.getElementById('host').innerHTML;
    fx.crossings.length = 0;
    const again = fx.adapter.get(document.querySelector('.card')).color;
    assert.ok(fx.crossings.length >= 1, 'an unclassifiable stylesheet must never be memoised');
    assert.equal(again, first);
    fx.adapter.dispose();
  });
}
disabledCase('an @media at-rule',
  '<style>@media (min-width:1px){.card{color:#010203}}.card{color:#112233}</style><div id="host"><div class="card">y</div></div>');
disabledCase('a nested rule',
  '<style>.card{color:#112233;& .title{color:#010203}}</style><div id="host"><div class="card">y</div></div>');
disabledCase('an unparsable selector prelude',
  '<style>.a!!!bad{color:#010203}.card{color:#112233}</style><div id="host"><div class="card">y</div></div>');

test('E7: a pseudo-element read is never memoised and stays correct across re-renders', () => {
  const html = '<style>.card::before{content:"x";color:#010203}.card{color:#112233}</style><div id="host"><div class="card">y</div></div>';
  const fx = makeFixture();
  const { document } = createEnvironment(html);
  const before = fx.adapter.get(document.querySelector('.card'), '::before').color;
  assert.equal(before, 'rgb(1, 2, 3)');
  assert.equal(fx.adapter.get(document.querySelector('.card')).color, 'rgb(17, 34, 51)');
  document.getElementById('host').innerHTML = document.getElementById('host').innerHTML;
  assert.equal(fx.adapter.get(document.querySelector('.card'), '::before').color, before);
  fx.adapter.dispose();
});

// ── State-pseudo soundness at the FACTORY level ──────────────────────────────
// The reachable gap: an AUTHOR stylesheet using a state pseudo the per-element signature does
// not capture (validity / target / placeholder / indeterminate / range / autofill / …). The
// gate must DISABLE the memo for such a sheet (every re-render re-crosses the backend), or a
// toggle of that state on an equal-signature element would be served a stale computed style.
// Control: a captured pseudo (:hover) must still ARM, proving the harness can arm here (so a
// disabled result is the gate's doing, not the UA sheet's).
function armsOnRerender(styleSheet) {
  const fx = makeFixture();
  const { document } = createEnvironment(styleSheet + '<div id="host"><div class="card">x</div></div>');
  snapshot((el) => fx.adapter.get(el), document, ALL);
  document.getElementById('host').innerHTML = document.getElementById('host').innerHTML;
  fx.crossings.length = 0;
  snapshot((el) => fx.adapter.get(el), document, ALL);
  const armed = fx.crossings.length === 0;
  fx.adapter.dispose();
  return armed;
}
test('E7 SOUNDNESS: a captured-state author sheet still ARMS (control)', () => {
  assert.equal(armsOnRerender('<style>.card:hover{color:red}.card{color:#112233}</style>'), true,
    ':hover is captured by the signature -> the memo must arm');
});
for (const pseudo of [':valid', ':invalid', ':target', ':placeholder-shown', ':indeterminate',
  ':default', ':in-range', ':out-of-range', ':autofill', ':user-invalid']) {
  test(`E7 SOUNDNESS: an author sheet using ${pseudo} DISABLES the memo`, () => {
    assert.equal(armsOnRerender(`<style>input${pseudo}{color:red}.card{color:#112233}</style>`), false,
      `${pseudo} reads uncaptured state -> the memo must be disabled, not armed`);
  });
}
