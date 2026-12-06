import assert from 'node:assert/strict';
import test from 'node:test';
import { parseSelectorList } from '../src/runtime/selectors.mjs';
import {
  classifySelectorFeatures,
  foldRawText,
  nodeMatchesGuard,
  buildElementSignature,
  splitStyleRules,
  newFeatures,
} from '../src/runtime/css-element-signature.mjs';

// Unit coverage for the SOUND core: the feature gate (classifySelectorFeatures /
// foldRawText), guard matching (nodeMatchesGuard) and the per-element serialization
// (buildElementSignature). These are the functions whose correctness makes the memo sound.

function classify(...selectors) {
  return classifySelectorFeatures(selectors.map((s) => parseSelectorList(s)));
}

test('plain class/type/descendant/child selectors stay bounded with no structural use', () => {
  const f = classify('.a .b', 'div > span.c', '#id[data-x]', ':not(.x).y');
  assert.equal(f.bounded, true);
  assert.equal(f.usesStructural, false);
  assert.equal(f.universalGuard, false);
  assert.deepEqual(f.guards, []);
});

test('own-state and :root/:scope-free pseudos stay bounded', () => {
  assert.equal(classify('input:checked', 'a:hover', 'p:lang(en)', ':root', '*').bounded, true);
});

test(':has disables the memo (reads descendants)', () => {
  assert.equal(classify('.a:has(.b)').bounded, false);
});
test(':empty disables the memo (reads children)', () => {
  assert.equal(classify('.a:empty').bounded, false);
});
test(':focus-within disables the memo (reads descendants)', () => {
  assert.equal(classify('.a:focus-within').bounded, false);
});
test('adjacent + and general-sibling ~ combinators disable the memo', () => {
  assert.equal(classify('.a + .b').bounded, false);
  assert.equal(classify('.a ~ .b').bounded, false);
});
test('a nested sibling combinator inside :is disables the memo', () => {
  assert.equal(classify(':is(.a ~ .b)').bounded, false);
});

test('a top-level :nth-child uses structural index and yields a tight class guard', () => {
  const f = classify('.grid .card:nth-child(2n)');
  assert.equal(f.bounded, true);
  assert.equal(f.usesStructural, true);
  assert.equal(f.universalGuard, false);
  assert.equal(f.guards.length, 1);
  assert.deepEqual(f.guards[0], { tag: null, id: null, classes: ['card'], attrs: [] });
});

test('a tight guard records tag, id and attribute names', () => {
  const f = classify('div#main[data-k]:last-child');
  assert.deepEqual(f.guards[0], { tag: 'div', id: 'main', classes: [], attrs: ['data-k'] });
});

test('a universal type guard drops the tag', () => {
  const f = classify('*:first-child');
  assert.deepEqual(f.guards[0], { tag: null, id: null, classes: [], attrs: [] });
});

test(':nth-child(... of S) reads sibling contents and disables the memo', () => {
  assert.equal(classify('.a:nth-child(2n of .b)').bounded, false);
});

test('a structural pseudo nested in :is forces the universal guard (bounded)', () => {
  const f = classify('.a:is(:nth-child(2n))');
  assert.equal(f.bounded, true);
  assert.equal(f.usesStructural, true);
  assert.equal(f.universalGuard, true);
});

test('a plain structural pseudo (:first-of-type) uses structural and guards', () => {
  const f = classify('li:first-of-type');
  assert.equal(f.usesStructural, true);
  assert.deepEqual(f.guards[0], { tag: 'li', id: null, classes: [], attrs: [] });
});

test('foldRawText flags off-path features and structural substrings, leaves clean text alone', () => {
  assert.equal(foldRawText('a:has(b){}', { bounded: true, usesStructural: false, universalGuard: false, guards: [] }).bounded, false);
  assert.equal(foldRawText('a + b{}', { bounded: true, usesStructural: false, universalGuard: false, guards: [] }).bounded, false);
  assert.equal(foldRawText('@media (min-width:1px){a{x:1}}', { bounded: true, usesStructural: false, universalGuard: false, guards: [] }).bounded, false);
  const structural = foldRawText('li:nth-child(2){}', { bounded: true, usesStructural: false, universalGuard: false, guards: [] });
  assert.equal(structural.usesStructural, true);
  assert.equal(structural.universalGuard, true);
  const clean = foldRawText('div{color:red}p.x{display:block}', { bounded: true, usesStructural: false, universalGuard: false, guards: [] });
  assert.equal(clean.bounded, true);
  assert.equal(clean.usesStructural, false);
});

function row(id, { tag = 'div', ns = null, parentId = null, childIds = [], attrs = [], state, nodeType = 1 } = {}) {
  return { id, nodeType, parentId, childIds, localName: tag, namespaceURI: ns, attributes: attrs, assignedSlotId: null, state };
}

test('nodeMatchesGuard respects tag, id, class and attribute requirements', () => {
  const el = row(1, { tag: 'div', attrs: [{ name: 'class', value: 'card alt', prefix: null }, { name: 'id', value: 'm', prefix: null }, { name: 'data-k', value: '', prefix: null }] });
  assert.equal(nodeMatchesGuard(el, { tag: 'div', id: null, classes: ['card'], attrs: [] }), true);
  assert.equal(nodeMatchesGuard(el, { tag: 'span', id: null, classes: [], attrs: [] }), false);
  assert.equal(nodeMatchesGuard(el, { tag: null, id: 'm', classes: ['alt'], attrs: ['data-k'] }), true);
  assert.equal(nodeMatchesGuard(el, { tag: null, id: 'x', classes: [], attrs: [] }), false);
  assert.equal(nodeMatchesGuard(el, { tag: null, id: null, classes: ['missing'], attrs: [] }), false);
  assert.equal(nodeMatchesGuard(el, { tag: null, id: null, classes: [], attrs: ['nope'] }), false);
});

test('nodeMatchesGuard whole-word class scan rejects substrings', () => {
  const el = row(1, { attrs: [{ name: 'class', value: 'cardboard', prefix: null }] });
  assert.equal(nodeMatchesGuard(el, { tag: null, id: null, classes: ['card'], attrs: [] }), false);
});

function fixtureTree() {
  // document(9) > html > body > grid > [card0, card1]; card0 has class card, card1 card alt
  const rowsById = new Map();
  const add = (r) => rowsById.set(r.id, r);
  add(row(9, { nodeType: 9, tag: undefined, childIds: [10] }));
  add(row(10, { tag: 'html', parentId: 9, childIds: [11] }));
  add(row(11, { tag: 'body', parentId: 10, childIds: [12] }));
  add(row(12, { tag: 'div', parentId: 11, childIds: [13, 14], attrs: [{ name: 'class', value: 'grid', prefix: null }] }));
  add(row(13, { tag: 'div', parentId: 12, childIds: [], attrs: [{ name: 'class', value: 'card', prefix: null }], state: { checked: false } }));
  add(row(14, { tag: 'div', parentId: 12, childIds: [], attrs: [{ name: 'class', value: 'card alt', prefix: null }], state: { checked: false } }));
  return rowsById;
}

test('buildElementSignature includes the whole ancestor path and only relevant structural data', () => {
  const rowsById = fixtureTree();
  const features = { bounded: true, usesStructural: true, universalGuard: false, guards: [{ tag: null, id: null, classes: ['card'], attrs: [] }] };
  const sigCard0 = buildElementSignature({ rowsById, documentElementId: 10, focusTargetId: null, nodeId: 13, features });
  const sigCard1 = buildElementSignature({ rowsById, documentElementId: 10, focusTargetId: null, nodeId: 14, features });
  assert.notEqual(sigCard0, sigCard1, 'the two cards differ (class + nth-child index)');
  // A card carries its sibling index (structural-relevant); the grid/body do not.
  assert.match(sigCard0, /\u0005/);
  // Moving the card changes its signature; an unrelated attribute on body would too.
  const moved = new Map(rowsById);
  moved.set(12, { ...rowsById.get(12), childIds: [14, 13] });
  const sigCard0Moved = buildElementSignature({ rowsById: moved, documentElementId: 10, focusTargetId: null, nodeId: 13, features });
  assert.notEqual(sigCard0, sigCard0Moved, 'reordering siblings changes the relevant index');
});

test('buildElementSignature omits structural data when no node is relevant', () => {
  const rowsById = fixtureTree();
  const features = { bounded: true, usesStructural: true, universalGuard: false, guards: [{ tag: 'nope', id: null, classes: [], attrs: [] }] };
  const sig = buildElementSignature({ rowsById, documentElementId: 10, focusTargetId: null, nodeId: 13, features });
  assert.doesNotMatch(sig, /\u0005/, 'no relevant node => no index/count in the signature');
});

test('buildElementSignature marks root and focus and reflects universal guard + no-structural', () => {
  const rowsById = fixtureTree();
  const plain = { bounded: true, usesStructural: false, universalGuard: false, guards: [] };
  const sigPlain = buildElementSignature({ rowsById, documentElementId: 10, focusTargetId: 13, nodeId: 13, features: plain });
  assert.match(sigPlain, /F/, 'focus target is marked');
  assert.match(sigPlain, /R/, 'root (html) is marked on the path');
  assert.doesNotMatch(sigPlain, /\u0005/, 'no structural data when usesStructural is false');
  const universal = { bounded: true, usesStructural: true, universalGuard: true, guards: [] };
  const sigUniversal = buildElementSignature({ rowsById, documentElementId: 10, focusTargetId: null, nodeId: 13, features: universal });
  assert.match(sigUniversal, /\u0005/, 'universal guard includes structural data on every node');
});

test('splitStyleRules returns the prelude of every flat top-level rule', () => {
  assert.deepEqual(splitStyleRules('.a{color:red}.b .c{display:block}'), ['.a', '.b .c']);
});
test('splitStyleRules strips comments and keeps strings (incl. braces) in preludes', () => {
  assert.deepEqual(splitStyleRules('/* c */.a{x:1}[data-x="{}"]{y:2}'), ['.a', '[data-x="{}"]']);
});
test('splitStyleRules keeps a string with a brace inside a declaration block', () => {
  assert.deepEqual(splitStyleRules('.a{content:"}"}.b{x:1}'), ['.a', '.b']);
});
test('splitStyleRules bails (null) on an at-rule', () => {
  assert.equal(splitStyleRules('@media (min-width:1px){.a{x:1}}'), null);
});
test('splitStyleRules bails on a nested rule block', () => {
  assert.equal(splitStyleRules('.a{.b{x:1}}'), null);
});
test('splitStyleRules bails on an unterminated string in a prelude', () => {
  assert.equal(splitStyleRules('[data-x="oops'), null);
});
test('splitStyleRules bails on an unterminated string in a block', () => {
  assert.equal(splitStyleRules('.a{content:"oops'), null);
});
test('splitStyleRules bails on an unterminated comment', () => {
  assert.equal(splitStyleRules('.a{x:1}/* nope'), null);
});
test('splitStyleRules bails on an unterminated block', () => {
  assert.equal(splitStyleRules('.a{color:red'), null);
});
test('splitStyleRules bails on a stray close brace', () => {
  assert.equal(splitStyleRules('}'), null);
});
test('splitStyleRules bails on trailing text without a block', () => {
  assert.equal(splitStyleRules('.a{x:1}.b'), null);
});
test('splitStyleRules bails on an empty prelude', () => {
  assert.equal(splitStyleRules('.a{x:1}{y:2}'), null);
});
test('splitStyleRules strips a comment inside a block', () => {
  assert.deepEqual(splitStyleRules('.a{x:1 /* c */ }.b{y:2}'), ['.a', '.b']);
});

test('nodeMatchesGuard handles a row with no class attribute against a class guard', () => {
  const el = row(1, { attrs: [] });
  assert.equal(nodeMatchesGuard(el, { tag: null, id: null, classes: ['card'], attrs: [] }), false);
  assert.equal(nodeMatchesGuard(el, { tag: null, id: null, classes: [], attrs: [] }), true);
});
test('nodeMatchesGuard matches a class at the end of the class list', () => {
  const el = row(1, { attrs: [{ name: 'class', value: 'a b card', prefix: null }] });
  assert.equal(nodeMatchesGuard(el, { tag: null, id: null, classes: ['card'], attrs: [] }), true);
});

test('newFeatures returns a fresh permissive accumulator', () => {
  const f = newFeatures();
  assert.deepEqual(f, { bounded: true, usesStructural: false, universalGuard: false, guards: [] });
});

test('buildElementSignature serializes attribute prefixes and reflects a non-element ancestor', () => {
  const rowsById = new Map();
  rowsById.set(9, row(9, { nodeType: 9, tag: undefined, childIds: [1] }));
  rowsById.set(1, row(1, { tag: 'use', ns: 'svg', parentId: 9, attrs: [{ name: 'href', value: '#x', prefix: 'xlink' }], state: { checked: false } }));
  const sig = buildElementSignature({ rowsById, documentElementId: 1, focusTargetId: null, nodeId: 1, features: newFeatures() });
  assert.match(sig, /xlink/);
  assert.match(sig, /#9/, 'the document node contributes its constant marker');
});

test('buildElementSignature tallies nth-of-type over same-type siblings only', () => {
  const rowsById = new Map();
  rowsById.set(1, row(1, { tag: 'div', parentId: null, childIds: [2, 3, 4] }));
  rowsById.set(2, row(2, { tag: 'span', parentId: 1 }));
  rowsById.set(3, row(3, { tag: 'p', parentId: 1 }));
  rowsById.set(4, row(4, { tag: 'p', parentId: 1 }));
  const features = { bounded: true, usesStructural: true, universalGuard: true, guards: [] };
  const sig4 = buildElementSignature({ rowsById, documentElementId: 1, focusTargetId: null, nodeId: 4, features });
  // p#4 is element-index 3 of 3, type-index 2 of 2.
  assert.match(sig4, /\u00053\/3\/2\/2/);
});

test('buildElementSignature treats a parentless node as its own only sibling', () => {
  const rowsById = new Map();
  rowsById.set(1, row(1, { tag: 'div', parentId: null, attrs: [{ name: 'class', value: 'card', prefix: null }] }));
  const features = { bounded: true, usesStructural: true, universalGuard: true, guards: [] };
  const sig = buildElementSignature({ rowsById, documentElementId: 1, focusTargetId: null, nodeId: 1, features });
  assert.match(sig, /\u00051\/1\/1\/1/);
});

// ── State-pseudo soundness (turbo-dom E7 hardening) ──────────────────────────
// The per-element signature captures only the element's OWN state that
// css-default-capture.selectorState records (checked / selected / disabled / required /
// readOnly / customElementState / hover / active / focus-visible), plus its attributes,
// localName+namespace, :root / :focus markers and structural position. A pseudo-class whose
// truth needs anything else — form validity, :target, placeholder, indeterminate, range,
// autofill, fullscreen, media state, custom :state(), the scoping root, link history — or
// any UNKNOWN / future pseudo, is NOT determined by the signature, so the gate MUST disable
// the memo (bounded=false); otherwise a state toggle on an equal-signature element would be
// served a silently-stale computed style. Unknown pseudos the parser rejects also disable
// (foldAuthorSource turns a parse failure into bounded=false), so the helper accepts either.
function soundlyHandled(selector) {
  let parsed;
  try { parsed = parseSelectorList(selector); } catch { return true; }
  return classifySelectorFeatures([parsed]).bounded === false;
}

const UNCAPTURED_STATE_PSEUDOS = [
  ':valid', ':invalid', ':user-valid', ':user-invalid',
  ':in-range', ':out-of-range',
  ':placeholder-shown', ':indeterminate', ':default', ':autofill',
  ':target',
  ':modal', ':popover-open', ':fullscreen', ':picture-in-picture',
  ':any-link', ':link', ':visited',
  ':playing', ':paused', ':seeking', ':buffering', ':stalled', ':muted', ':volume-locked',
  ':scope', ':current', ':past', ':future',
];
for (const pseudo of UNCAPTURED_STATE_PSEUDOS) {
  test(`gate: uncaptured pseudo ${pseudo} disables the memo (bare, compound, nested)`, () => {
    assert.ok(soundlyHandled(`a${pseudo}`), `${pseudo} alone must disable`);
    assert.ok(soundlyHandled(`a.b${pseudo}`), `${pseudo} in a compound must disable`);
    assert.ok(soundlyHandled(`.x ${pseudo}`), `${pseudo} on the subject must disable`);
    assert.ok(soundlyHandled(`:is(a${pseudo})`), `:is(${pseudo}) must disable`);
    assert.ok(soundlyHandled(`:not(${pseudo})`), `:not(${pseudo}) must disable`);
    assert.ok(soundlyHandled(`:where(div, a${pseudo})`), `:where(.., ${pseudo}) must disable`);
  });
}

// An unknown / future pseudo that the parser rejects today must disable; this guards the
// forward-compat property: a pseudo added to the engine WITHOUT a matching signature capture
// is caught by the gate's allowlist default, never silently armed.
test('gate: an unknown pseudo is not armed (parser rejects it, gate would disable it)', () => {
  assert.ok(soundlyHandled('a:totally-made-up-future-state'));
  assert.ok(soundlyHandled('a:state(foo)'));
});

// :dir(..) resolves dir=auto from the element's text content, which the signature does not
// capture, so it must disable (unlike :lang(..), whose source attribute is on the path).
test('gate: :dir(..) disables but :lang(..) stays armed', () => {
  assert.ok(soundlyHandled('a:dir(ltr)'), ':dir must disable');
  assert.equal(classifySelectorFeatures([parseSelectorList('a:lang(en)')]).bounded, true, ':lang must stay armed');
});

// The common pseudos the signature DOES capture must keep the memo armed, or E7 never fires
// on a realistic sheet. These parse in the Chrome-156 engine; the gate must leave bounded=true.
const CAPTURED_STATE_PSEUDOS = [
  ':root', ':focus', ':focus-visible', ':hover', ':active',
  ':checked', ':disabled', ':enabled', ':required', ':optional',
  ':read-only', ':read-write', ':defined',
];
for (const pseudo of CAPTURED_STATE_PSEUDOS) {
  test(`gate: captured pseudo ${pseudo} keeps the memo armed`, () => {
    const parsed = parseSelectorList(`a${pseudo}`);
    assert.equal(classifySelectorFeatures([parsed]).bounded, true, `${pseudo} must stay armed`);
  });
}

// foldRawText is the UA sheet's conservative scan. It must also disable on an uncaptured state
// pseudo (defense for a future UA sheet), while leaving the current UA pseudos (:not, :root)
// and captured state pseudos armed.
for (const name of ['target', 'valid', 'invalid', 'in-range', 'out-of-range',
  'placeholder-shown', 'indeterminate', 'default', 'autofill', 'modal', 'popover-open',
  'fullscreen', 'picture-in-picture', 'user-invalid', 'any-link']) {
  test(`foldRawText: UA text using :${name} disables the memo`, () => {
    const acc = newFeatures();
    foldRawText(`x:${name}{color:red}`, acc);
    assert.equal(acc.bounded, false, `:${name} in UA text must disable`);
  });
}
test('foldRawText: UA text using only captured / handled pseudos stays armed', () => {
  const acc = newFeatures();
  foldRawText(':root{color:#000}input:not([type]):hover:checked:disabled{color:red}', acc);
  assert.equal(acc.bounded, true, 'captured/handled pseudos must not disable the UA scan');
});
