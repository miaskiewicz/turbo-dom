import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

// A single document that exercises every resolution branch of the version-cached label index:
// for= association, duplicate for= targets sharing one control, first-id-wins blocking (by a
// non-labelable first element and by a duplicate id), for="" and for=missing, nested labels,
// a nested label with no labelable descendant, an empty id, and a labelable control with no label.
const FIXTURE = [
  '<form>',
  '<span id="">spacer</span>',          // id="" -> id!=='' false branch
  '<label id=la for=c1>A</label>',       // for=c1 (first distinct forId)
  '<label id=lb for=c1>B</label>',       // for=c1 again (forCache hit; second label for same control)
  '<input id=c1>',                        // first #c1 -> labelable -> owns la, lb
  '<input id=c1>',                        // duplicate #c1 (firstById hit) -> owns nothing
  '<label id=lc for=missing>C</label>',   // for -> missing id (first===undefined)
  '<label id=ld for="">D</label>',        // for="" (forId==='' branch)
  '<label id=le>text only</label>',       // nested, no labelable descendant (pending-leave)
  '<label id=lf>F<input id=c2></label>',  // nested -> c2 (pending loop runs)
  '<div id=dup>x</div>',                  // first #dup, NOT labelable
  '<label id=lg for=dup>G</label>',       // for=dup -> blocked by non-labelable first #dup
  '<input id=dup>',                       // duplicate #dup, labelable but not first
  '<input id=lonely>',                    // labelable, no label -> []
  '</form>',
].join('');

function env() {
  const { document } = createEnvironment(FIXTURE);
  const by = id => document.getElementById(id);
  return { document, by };
}
const labelsOf = el => Array.from(el.labels);

test('for= association, duplicate targets, and document order', () => {
  const { by } = env();
  assert.deepEqual(labelsOf(by('c1')), [by('la'), by('lb')]); // both for=c1, in document order
});

test('first-ID-wins: a duplicate id never gets the label', () => {
  const { document } = env();
  const c1s = document.querySelectorAll('#c1');
  assert.equal(c1s.length, 2);
  assert.deepEqual(labelsOf(c1s[1]), []); // second #c1 owns nothing
});

test('first-ID-wins: a non-labelable first element blocks a later labelable duplicate', () => {
  const { document } = env();
  const dup = document.querySelectorAll('#dup'); // [div, input]
  assert.deepEqual(labelsOf(dup[1]), []); // lg is blocked by the div#dup that comes first
});

test('nested label resolves to its first labelable descendant', () => {
  const { by } = env();
  assert.deepEqual(labelsOf(by('c2')), [by('lf')]);
});

test('labelable control with no label returns an empty array', () => {
  const { by } = env();
  assert.deepEqual(labelsOf(by('lonely')), []); // labels===undefined in the map
});

test('for=missing and for="" associate with nothing', () => {
  const { document } = env();
  // No labelable element claims lc/ld; nothing in the form carries them.
  for (const el of document.querySelectorAll('input'))
    assert.ok(!labelsOf(el).some(l => l.id === 'lc' || l.id === 'ld'));
});

test('each .labels read returns a fresh array', () => {
  const { by } = env();
  const c1 = by('c1');
  assert.notEqual(c1.labels, c1.labels);
  assert.deepEqual(Array.from(c1.labels), Array.from(c1.labels));
});

test('a detached labelable element has no association root', () => {
  const { document } = env();
  assert.deepEqual(document.createElement('input').labels, []); // !root branch
});

test('dynamic add/remove of a label re-resolves (version invalidation)', () => {
  const { document, by } = env();
  const c1 = by('c1');
  assert.deepEqual(labelsOf(c1), [by('la'), by('lb')]); // build at version v0

  const extra = document.createElement('label');
  extra.setAttribute('for', 'c1');
  extra.id = 'lx';
  by('c1').parentNode.appendChild(extra); // mutation bumps __version -> rebuild
  assert.deepEqual(labelsOf(c1), [by('la'), by('lb'), extra]);

  extra.remove(); // another bump -> rebuild
  assert.deepEqual(labelsOf(c1), [by('la'), by('lb')]);

  // Re-targeting via setAttribute('for') also bumps the version and re-resolves.
  by('la').setAttribute('for', 'c2');
  assert.deepEqual(labelsOf(c1), [by('lb')]);
  assert.deepEqual(labelsOf(by('c2')), [by('la'), by('lf')]); // document order: la precedes lf
});

test('repeated reads at one version build the index exactly once', () => {
  const { document, by } = env();
  // Count how many times the walk reads a node's live children. A cache hit adds none.
  const nodes = [document, document.documentElement, document.head, document.body,
    ...document.querySelectorAll('*')];
  for (const n of nodes) n.__children();
  let reads = 0;
  for (const n of nodes) {
    const kids = n.__kids;
    Object.defineProperty(n, '__kids', { configurable: true, get() { reads++; return kids; } });
  }
  const c1 = by('c1');
  c1.labels;                       // builds (reads > 0)
  const afterBuild = reads;
  assert.ok(afterBuild > 0, 'first read walks the tree');
  for (let i = 0; i < 20; i++) c1.labels; // 20 more reads at the same version
  assert.equal(reads, afterBuild, 'no further walks: index reused');
});

test('shadow trees are indexed per-root without leaking across the host boundary', () => {
  const { document } = createEnvironment('<div id=host></div><label id=outer for=x>OUT</label><input id=x>');
  const host = document.getElementById('host');
  const shadow = host.attachShadow({ mode: 'open' });
  shadow.innerHTML = '<label id=inner for=x>IN</label><input id=x>';
  const shadowInput = shadow.querySelector('input'), shadowLabel = shadow.querySelector('label');
  const docInput = document.getElementById('x'), docLabel = document.getElementById('outer');
  // Each root resolves only within itself.
  assert.deepEqual(Array.from(shadowInput.labels), [shadowLabel]);
  assert.deepEqual(Array.from(docInput.labels), [docLabel]);
  // A shadow mutation bumps the shared document version, so the shadow index re-resolves.
  const added = document.createElement('label');
  added.setAttribute('for', 'x');
  shadow.appendChild(added);
  assert.deepEqual(Array.from(shadowInput.labels), [shadowLabel, added]);
});
