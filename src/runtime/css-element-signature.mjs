// E7 per-element content-signature memo — the SOUND core.
//
// A per-element signature is a canonical, id-free serialization of exactly the inputs
// that determine THAT element's computed style, so two (element, document) states with
// equal signatures are GUARANTEED to have equal computed style. The proof rests on two
// facts:
//
//   (1) computedStyle(E) is a pure function of the matched declarations along E's
//       ancestor-or-self path (inheritance only flows parent -> child; non-inherited
//       values come from E's own matched set) + the compiled stylesheet + the
//       environment. Nothing off that path can affect E except by changing the matched
//       set of some node ON the path.
//
//   (2) Under the FEATURE GATE below, a selector can only read, for any node it tests,
//       that node's own compound features (type/namespace/attributes/own selector-state,
//       root-ness, focus-ness) and — for the structural-position pseudos — that node's
//       sibling index/count, and its ANCESTORS (descendant / child combinators). It can
//       never read siblings' contents, following siblings, or descendants (`:has()`,
//       `:empty`, `:focus-within`, `+`, `~`, `:nth-*(... of S)` are all rejected by the
//       gate, which then DISABLES the memo for that whole stylesheet).
//
// Therefore the signature = compiled-stylesheet key (keyed by the factory) + environment
// (keyed by the factory) + the prepare fingerprint (sheet origin/media/disabled/scope,
// supplied by the adapter) + for each node root..E: its base contribution (identity +
// every attribute + every own selector-state + root-ness + focus-ness) and, ONLY for a
// node that is "structural-relevant", its sibling index/count. A node is structural-
// relevant iff its OWN identity matches the own simple selectors of some stylesheet
// compound that carries a structural-position pseudo (a conservative over-approximation:
// the real match also needs the compound's ancestor part, which we ignore, so we can only
// ever mark MORE nodes relevant than necessary — that costs extra misses, never a wrong
// reuse). Including index/count only for relevant nodes is what lets an element survive a
// partial document change (e.g. empty sibling containers that no `:nth-*` selector can
// ever observe) that E1's whole-document digest could not.
//
// Everything here is a pure function of (parsed selectors, captured node rows). No DOM
// access, no mutation. Soundness lives in classifySelectorFeatures (the gate) and
// buildElementSignature (the serialization); the adapter and factory only wire them.

// Structural-position pseudos: read sibling index and/or count, nothing else about the
// siblings. Plain (no `of S`) they are bounded and handled by the index/count data; with
// `of S` they also read siblings' contents and are rejected by the gate.
const STRUCTURAL = new Set([
  'first-child', 'last-child', 'only-child',
  'first-of-type', 'last-of-type', 'only-of-type',
  'nth-child', 'nth-last-child', 'nth-of-type', 'nth-last-of-type',
]);
const NTH = new Set(['nth-child', 'nth-last-child', 'nth-of-type', 'nth-last-of-type']);
// The forgiving / unforgiving selector-list pseudos: recurse into their arguments.
const LIST_PSEUDO = new Set(['not', 'is', 'where', '-webkit-any']);
// Sibling combinators read preceding siblings and their contents -> off-path.
const SIBLING_COMBINATOR = new Set(['+', '~']);
// Pseudo-classes whose truth is FULLY determined by the per-element signature: the element's
// own state that css-default-capture.selectorState records (checked / disabled / enabled is
// its complement / required / optional is its complement / readOnly / customElementState /
// hover / active / focus-visible), plus the :root and :focus markers. A node with an equal
// signature is equal on every one of these, so a rule using only them cannot distinguish two
// equal-signature nodes. Every OTHER pseudo-class — form validity (:valid / :invalid / :in-range
// / :placeholder-shown / :indeterminate / :default / :autofill / :user-*), :target, media
// state, :link / :visited, :scope, :host, :state(), :fullscreen / :modal / :popover-open, and
// any UNKNOWN or future pseudo — reads state the signature does not capture, so it DISABLES the
// memo (the allowlist default in classifyPseudo). Adding a name here REQUIRES capturing that
// state in selectorState, or the memo would serve a stale value when the state toggles.
const SIGNATURE_BOUND_PSEUDO = new Set([
  'root', 'focus', 'focus-visible', 'hover', 'active',
  'checked', 'disabled', 'enabled', 'required', 'optional',
  'read-only', 'read-write', 'defined',
  // :lang(..) resolves against the nearest lang attribute on the ancestor-or-self path (all
  // path attributes are captured) plus the version-constant document default -> determined by
  // the signature. :dir() is NOT here: dir=auto resolves from the element's text content,
  // which the signature does not capture.
  'lang',
]);

// Read a pseudo's parsed argument AST (non-enumerable on the token).
function pseudoParsed(pseudo) {
  const descriptor = Object.getOwnPropertyDescriptor(pseudo, 'parsed');
  return descriptor === undefined ? undefined : descriptor.value;
}

// Scan ONE compound's pseudos for off-path features and structural use. Nested selector
// lists recurse through scanComplex. `direct` is true for a compound whose structural
// pseudo yields a tight guard (a top-level compound of a top-level selector); a structural
// pseudo found anywhere else forces the universal guard (every node relevant).
function classifyPseudo(pseudo, acc, direct) {
  const name = pseudo.name;
  if (NTH.has(name) && pseudoParsed(pseudo)?.of != null) { acc.bounded = false; return; }
  if (STRUCTURAL.has(name)) { acc.usesStructural = true; if (!direct) acc.universalGuard = true; return; }
  if (LIST_PSEUDO.has(name)) { scanList(pseudoParsed(pseudo)?.list, acc); return; }
  // Allowlist default: anything not proven captured by the signature (the UNBOUNDED pseudos
  // that read off-path, every uncaptured state pseudo, and any unknown/future one) disables.
  if (!SIGNATURE_BOUND_PSEUDO.has(name)) acc.bounded = false;
}
function scanCompound(compound, acc, direct) {
  const pseudos = compound.pseudos;
  for (let index = 0; index < pseudos.length; index++) classifyPseudo(pseudos[index], acc, direct);
  if (direct) collectTightGuard(compound, acc);
}

// A top-level compound carries a direct structural pseudo iff one of its own pseudos is a
// structural-position pseudo (not nested in a list pseudo).
function compoundHasStructural(compound) {
  const pseudos = compound.pseudos;
  for (let index = 0; index < pseudos.length; index++) if (STRUCTURAL.has(pseudos[index].name)) return true;
  return false;
}

// The tight guard for a top-level compound that carries a structural pseudo: its own
// positive simple selectors. A node is relevant to this compound only if it has all of
// them (the compound's ancestor part is ignored -> conservative over-inclusion).
function collectTightGuard(compound, acc) {
  if (!compoundHasStructural(compound)) return;
  acc.guards.push({
    tag: compound.tag === '*' ? null : compound.tag,
    id: compound.id,
    classes: compound.classes.slice(),
    attrs: compound.attrs.map((attr) => attr.name),
  });
}

// Recurse into a nested selector list (from :is/:where/:not/-webkit-any). A structural
// pseudo found here cannot yield a clean per-node guard, so it forces the universal guard.
function scanList(list, acc) {
  if (!list) return;
  for (let index = 0; index < list.length; index++) scanComplex(list[index], acc, false);
}

// Scan a complex selector. `topLevel` marks the stylesheet's own selectors (their rightmost
// and intermediate compounds can yield tight guards); nested lists pass false.
function scanComplex(complex, acc, topLevel) {
  const rest = complex.rest;
  for (let index = 0; index < rest.length; index++) {
    if (SIBLING_COMBINATOR.has(rest[index].combinator)) acc.bounded = false;
  }
  scanCompound(complex.first, acc, topLevel);
  for (let index = 0; index < rest.length; index++) scanCompound(rest[index].compound, acc, topLevel);
}

// A fresh gate accumulator. `bounded` false => the memo is disabled for this stylesheet;
// `usesStructural` => structural index/count is relevant; `universalGuard` => every node is
// structural-relevant (no tight guard could be extracted); `guards` => tight relevance
// guards (a node is relevant iff it matches one).
export function newFeatures() {
  return { bounded: true, usesStructural: false, universalGuard: false, guards: [] };
}
// Scan one parsed selector list (a stylesheet selector prelude) INTO an accumulator.
export function scanSelectorList(list, acc) {
  for (let index = 0; index < list.length; index++) scanComplex(list[index], acc, true);
}
// Classify a list of parsed selector lists into a fresh verdict (used by unit tests).
export function classifySelectorFeatures(selectorLists) {
  const acc = newFeatures();
  for (let outer = 0; outer < selectorLists.length; outer++) scanSelectorList(selectorLists[outer], acc);
  return acc;
}

// ── Conservative stylesheet rule splitter ───────────────────────────────────
// The native source capture hands the WHOLE <style> text as one source, so we must see
// every rule's selector to classify soundly (a `:has()` in rule 7 must still disable the
// memo). splitStyleRules returns the prelude of every FLAT top-level style rule, or null
// when it cannot be certain it saw the whole sheet (an at-rule, a nested rule, an
// unterminated string/comment, or stray text). On null the caller falls back to the sound
// raw-text scan (foldRawText), so soundness never depends on this splitter being complete
// — only on it never reporting a prelude set that misrepresents the sheet, which it cannot
// do: it bails on anything it does not fully consume.
function skipComment(text, i) {
  const end = text.indexOf('*/', i + 2);
  return end === -1 ? -1 : end + 2;
}
function skipString(text, i, quote) {
  let at = i + 1;
  while (at < text.length) {
    const c = text[at];
    if (c === '\\') { at += 2; continue; }
    if (c === quote) return at + 1;
    at++;
  }
  return -1;
}
function blockStep(text, state) {
  const c = text[state.i];
  if (c === '/' && text[state.i + 1] === '*') { const j = skipComment(text, state.i); if (j === -1) return 'bail'; state.i = j; return 'go'; }
  if (c === '"' || c === "'") { const j = skipString(text, state.i, c); if (j === -1) return 'bail'; state.i = j; return 'go'; }
  if (c === '{') return 'bail';
  if (c === '}') { state.i += 1; return 'close'; }
  state.i += 1;
  return 'go';
}
// Skip a flat rule block starting at `text[i] === '{'`. Returns the index after its '}', or
// -1 on a nested '{', an unterminated string/comment, or EOF (all -> caller bails).
function skipBlock(text, i) {
  const state = { i: i + 1 };
  while (state.i < text.length) {
    const result = blockStep(text, state);
    if (result === 'bail') return -1;
    if (result === 'close') return state.i;
  }
  return -1;
}
function openBlock(text, state) {
  const trimmed = state.prelude.trim();
  if (trimmed === '' || trimmed[0] === '@') return false;
  const end = skipBlock(text, state.i);
  if (end === -1) return false;
  state.preludes.push(state.prelude);
  state.prelude = '';
  state.i = end;
  return true;
}
function ruleStep(text, state) {
  const c = text[state.i];
  if (c === '/' && text[state.i + 1] === '*') { const j = skipComment(text, state.i); if (j === -1) return false; state.i = j; return true; }
  if (c === '"' || c === "'") { const j = skipString(text, state.i, c); if (j === -1) return false; state.prelude += text.slice(state.i, j); state.i = j; return true; }
  if (c === '{') return openBlock(text, state);
  if (c === '}') return false;
  state.prelude += c; state.i += 1;
  return true;
}
export function splitStyleRules(text) {
  const state = { i: 0, prelude: '', preludes: [] };
  while (state.i < text.length) if (!ruleStep(text, state)) return null;
  return state.prelude.trim() === '' ? state.preludes : null;
}

// Fold a raw stylesheet text (the UA sheet, which we do not parse rule-by-rule) into the
// gate conservatively: any off-path feature disables the memo; any structural-position
// substring forces the universal guard. Only ever over-restricts, so it stays sound for
// any UA text.
// Any at-rule (@media / @container / @scope / @layer / …) carries scoping, container-query
// or cascade-layer semantics a raw scan cannot model, so its presence disables the memo.
// The off-path state pseudos a raw UA scan disables on: every state pseudo NOT in
// classifyPseudo's SIGNATURE_BOUND_PSEUDO allowlist (form validity, :target, media state,
// link history, :scope, …). A denylist (not an allowlist) because foldRawText scans the UA
// text whole — selectors and declaration bodies together — so an allowlist would trip on
// value keywords; these names never appear as CSS values. A `(?![-a-z])` tail stops a prefix
// from matching a longer name. Kept in sync with SIGNATURE_BOUND_PSEUDO.
const UA_OFF_PATH_PSEUDO = [
  'target', 'target-within', 'valid', 'invalid', 'user-valid', 'user-invalid',
  'in-range', 'out-of-range', 'placeholder-shown', 'indeterminate', 'default',
  'autofill', 'modal', 'popover-open', 'fullscreen', 'picture-in-picture',
  'any-link', 'link', 'visited', 'local-link', 'scope', 'current', 'past', 'future',
  'playing', 'paused', 'seeking', 'buffering', 'stalled', 'muted', 'volume-locked', 'dir',
];
const UA_UNBOUNDED = new RegExp(
  ':has\\(|:empty|:focus-within|[+~@]|' +
    UA_OFF_PATH_PSEUDO.map((name) => ':' + name + '(?![-a-z])').join('|'),
);
const UA_STRUCTURAL = /:nth-|:first-child|:last-child|:only-child|:first-of-type|:last-of-type|:only-of-type/;
export function foldRawText(text, acc) {
  const lower = text.toLowerCase();
  if (UA_UNBOUNDED.test(lower)) acc.bounded = false;
  if (UA_STRUCTURAL.test(lower)) { acc.usesStructural = true; acc.universalGuard = true; }
  return acc;
}

function rowClassList(row) {
  const attributes = row.attributes;
  for (let index = 0; index < attributes.length; index++) {
    if (attributes[index].name === 'class') return attributes[index].value;
  }
  return '';
}
// Whole-word class membership scan (no allocation of a class array).
function hasClass(classText, name) {
  let at = classText.indexOf(name);
  while (at !== -1) {
    const before = at === 0 || /\s/.test(classText[at - 1]);
    const afterAt = at + name.length;
    const after = afterAt === classText.length || /\s/.test(classText[afterAt]);
    if (before && after) return true;
    at = classText.indexOf(name, at + 1);
  }
  return false;
}
function rowAttr(row, name) {
  const attributes = row.attributes;
  for (let index = 0; index < attributes.length; index++) if (attributes[index].name === name) return attributes[index];
  return undefined;
}

function hasAllClasses(row, classes) {
  if (classes.length === 0) return true;
  const classText = rowClassList(row);
  for (let index = 0; index < classes.length; index++) if (!hasClass(classText, classes[index])) return false;
  return true;
}
function hasAllAttrs(row, attrs) {
  for (let index = 0; index < attrs.length; index++) if (rowAttr(row, attrs[index]) === undefined) return false;
  return true;
}
// Does node `row` match a tight guard (all of its positive simple selectors)?
export function nodeMatchesGuard(row, guard) {
  if (guard.tag !== null && row.localName !== guard.tag) return false;
  if (guard.id !== null && rowAttr(row, 'id')?.value !== guard.id) return false;
  return hasAllClasses(row, guard.classes) && hasAllAttrs(row, guard.attrs);
}

// Is `row` structural-relevant under `features`? Universal => always; otherwise it must
// match at least one tight guard.
function structuralRelevant(row, features) {
  if (features.universalGuard) return true;
  const guards = features.guards;
  for (let index = 0; index < guards.length; index++) if (nodeMatchesGuard(row, guards[index])) return true;
  return false;
}

function serializeAttributes(row) {
  const attributes = row.attributes;
  let text = '';
  for (let index = 0; index < attributes.length; index++) {
    const attr = attributes[index];
    text += '|' + (attr.prefix ?? '') + '\u0001' + attr.name + '\u0002' + attr.value;
  }
  return text;
}
function serializeState(state) {
  if (state === undefined) return '';
  const names = Object.keys(state);
  let text = '';
  for (let index = 0; index < names.length; index++) text += '\u0003' + names[index] + '=' + state[names[index]];
  return text;
}

// {elementIndex, elementCount, typeIndex, typeCount} of `row` among its parent's element
// children (counting nth-child-style over all element siblings, nth-of-type over same
// localName+namespace). A parentless element is its own only sibling (matches the engine).
function tallySibling(child, row, tally) {
  if (child === undefined || child.nodeType !== 1) return;
  tally.elemCount++;
  if (child.localName === row.localName && child.namespaceURI === row.namespaceURI) tally.typeCount++;
  if (child.id === row.id) { tally.elemIndex = tally.elemCount; tally.typeIndex = tally.typeCount; }
}
function siblingCounts(rowsById, row) {
  const parent = row.parentId === null ? undefined : rowsById.get(row.parentId);
  if (parent === undefined) return '1/1/1/1';
  const childIds = parent.childIds;
  const tally = { elemCount: 0, elemIndex: 0, typeCount: 0, typeIndex: 0 };
  for (let index = 0; index < childIds.length; index++) tallySibling(rowsById.get(childIds[index]), row, tally);
  return tally.elemIndex + '/' + tally.elemCount + '/' + tally.typeIndex + '/' + tally.typeCount;
}

function nodeContribution(rowsById, row, docElementId, focusId, features) {
  // Only element ancestors carry selector-relevant data; the document node (the single
  // non-element on an element's ancestor path) contributes a constant marker.
  if (row.nodeType !== 1) return '\n#' + row.nodeType;
  const isRoot = row.id === docElementId ? 'R' : '';
  const isFocus = row.id === focusId ? 'F' : '';
  let text = '\n' + row.localName + '\u0004' + (row.namespaceURI ?? '') + isRoot + isFocus +
    serializeAttributes(row) + serializeState(row.state);
  if (features.usesStructural && structuralRelevant(row, features)) text += '\u0005' + siblingCounts(rowsById, row);
  return text;
}

// Build E's per-element signature. `rowsById` maps node id -> selector row; `nodeId` is E.
// The returned string is deterministic for equal (element, document) states and, under the
// gate, equal strings guarantee equal computed style (see the file header proof).
export function buildElementSignature({ rowsById, documentElementId, focusTargetId, nodeId, features }) {
  const path = [];
  let current = rowsById.get(nodeId);
  while (current !== undefined) {
    path.push(current);
    current = current.parentId === null ? undefined : rowsById.get(current.parentId);
  }
  let text = '';
  for (let index = path.length - 1; index >= 0; index--) {
    text += nodeContribution(rowsById, path[index], documentElementId, focusTargetId, features);
  }
  return text;
}
