// Partial computed-style cascade — resolves getComputedStyle from injected <style>
// sheets (emotion/MUI `.css-HASH { … }`), inline styles, and specificity ordering (Selectors 4
// specificity per rule item, selectors.mjs `specificity()`, then source order).
//
// PERF: every hot path (parse, querySelectorAll, getElementsBy*, matching, events)
// NEVER calls getComputedStyle — only test assertions do. So all work here is lazy,
// gated behind getComputedStyle, and memoized on DOM and live CSS state. Zero bytes are
// added to any benchmarked path.
//
// HONEST: this only ever returns values that come from a REAL matched rule or inline
// style (or inherited from one — see INHERITED). A property no stylesheet/inline set
// still reads '' — it never invents layout/cascade numbers or initial values. Out of
// scope (return ''): @media/@supports/@keyframes, :hover & other stateful
// pseudo-classes, pseudo-elements, the `inherit`/`initial`/`unset` keywords,
// CSS custom-property resolution. Colors ARE canonicalized to rgb()/rgba() (color.mjs)
// and bare-0 lengths to `0px`, matching what a browser serializes.

import { compareSpecificity, matchesSelector, matchesSlotted, ruleSelectors, specificity } from './selectors.mjs';
import { COLOR_PROPS, canonicalizeColor } from './color.mjs';
import { ensureCssState } from './css-invalidation.mjs';

const computedStyles = new WeakMap();
const computedStyleGet = computedStyles.get.bind(computedStyles);
const computedStyleSet = computedStyles.set.bind(computedStyles);

const kebab = (s) => s.replace(/[A-Z]/g, (m) => '-' + m.toLowerCase());

// Longhand → shorthand fallback for single-token shorthands of the computed map (the inline
// el.style itself expands shorthands since turbo-dom#90, css-shorthand.mjs).
const SHORTHAND_OF = {
  'background-color': 'background',
  'margin-top': 'margin', 'margin-right': 'margin', 'margin-bottom': 'margin', 'margin-left': 'margin',
  'padding-top': 'padding', 'padding-right': 'padding', 'padding-bottom': 'padding', 'padding-left': 'padding',
};

// Length properties whose bare `0` real browsers serialize as `0px` in computed style.
const LENGTH_PROPS = new Set([
  'width', 'height', 'min-width', 'max-width', 'min-height', 'max-height',
  'top', 'right', 'bottom', 'left', 'flex-basis', 'gap', 'row-gap', 'column-gap',
  'margin-top', 'margin-right', 'margin-bottom', 'margin-left',
  'padding-top', 'padding-right', 'padding-bottom', 'padding-left',
  'border-width', 'border-top-width', 'border-right-width', 'border-bottom-width', 'border-left-width',
  'font-size', 'letter-spacing', 'word-spacing', 'text-indent',
]);

const BORDER_STYLES = new Set(['none', 'hidden', 'dotted', 'dashed', 'solid', 'double', 'groove', 'ridge', 'inset', 'outset']);

// Expand the common shorthands into longhands so longhand computed getters resolve
// (e.g. `border:1px solid` → borderWidth '1px'). Cheap, test-time only; later
// declarations of the same longhand override naturally (cascade order preserved).
function setProp(map, name, val) {
  map.set(name, val);
  if (name === 'margin' || name === 'padding') setBoxSides(map, name, val);
  else if (name === 'border') setBorder(map, val);
  else if (name === 'background' && !/\s/.test(val.trim())) {
    map.set('background-color', val.trim());
  }
}
// `margin` / `padding`: the 1–4 value side expansion.
function setBoxSides(map, name, val) {
  const t = val.trim().split(/\s+/);
  const top = t[0], right = t[1] ?? top, bottom = t[2] ?? top, left = t[3] ?? right;
  map.set(name + '-top', top); map.set(name + '-right', right);
  map.set(name + '-bottom', bottom); map.set(name + '-left', left);
}
// `border`: width / style / color by the shape of each value.
function setBorder(map, val) {
  let width, style, color;
  for (const p of val.trim().split(/\s+/)) {
    if (BORDER_STYLES.has(p)) style = p;
    else if (/^(thin|medium|thick)$/.test(p) || /^[\d.]+(px|em|rem|%|pt|vh|vw)?$/.test(p)) width = p;
    else color = p;
  }
  if (width !== undefined) { map.set('border-width', width); for (const s of ['top', 'right', 'bottom', 'left']) map.set(`border-${s}-width`, width); }
  if (style !== undefined) map.set('border-style', style);
  if (color !== undefined) map.set('border-color', color);
}

function parseDecls(text, into) {
  const map = into || new Map();
  for (const decl of text.split(';')) {
    const c = decl.indexOf(':');
    if (c === -1) continue;
    const name = decl.slice(0, c).trim().toLowerCase();
    if (!name) continue;
    setProp(map, name, decl.slice(c + 1).trim().replace(/\s*!\s*important\s*$/i, ''));
  }
  return map;
}

// Brace-depth scan: emit only depth-1 rules whose selector isn't an at-rule; the
// bodies of @media/@keyframes (nested braces) are skipped wholesale.
function parseStylesheetStep(css, j, i, order, rules) {
  if (css[j] === ';') return { order: order + 1, i: j + 1 };
  if (css[j] === '}') return { order, i: j + 1 };
  const sel = css.slice(i, j).trim();
  const k = blockEnd(css, j + 1);
  if (sel && sel[0] !== '@') order = pushRules(sel, parseDecls(css.slice(j + 1, k - 1)), order, rules);
  else order++;
  return { order, i: k };
}

function parseStylesheet(css, startOrder, rules) {
  css = css.replace(/\/\*[\s\S]*?\*\//g, '');
  let order = startOrder, i = 0;
  const n = css.length;
  while (i < n) {
    let j = i;
    while (j < n && css[j] !== '{' && css[j] !== '}' && css[j] !== ';') j++;
    if (j >= n) break;
    const step = parseStylesheetStep(css, j, i, order, rules);
    order = step.order; i = step.i;
  }
  return order;
}
// The index just past the `}` closing the block whose body starts at `k` (the input's
// end when unclosed).
function blockEnd(css, k) {
  let depth = 1;
  while (k < css.length && depth > 0) { const ch = css[k]; if (ch === '{') depth++; else if (ch === '}') depth--; k++; }
  return k;
}
// The rules of a style rule with prelude `sel`; returns the next source order.
function pushRules(sel, decls, order, rules) {
  // the prelude is a selector LIST split at top-level commas only (`:is(a, b)` stays
  // whole); an invalid list drops the whole rule, as in a browser; each item carries its
  // Selectors 4 specificity (mirrors rtdom::cascade::parse_stylesheet)
  if (decls.size) for (const t of ruleSelectors(sel)) {
    rules.push({ selector: t, decls, spec: specificity(t), order: order++ });
  }
  return order;
}

function buildIndex(scope) {
  // scope is always a Document or ShadowRoot — both expose getElementsByTagName.
  const styles = scope.getElementsByTagName('style');
  const rules = [];
  let order = 0;
  for (let i = 0; i < styles.length; i++) {
    order = parseStylesheet(styles[i].textContent || '', order, rules);
    // CSS-in-JS engines inject via sheet.insertRule(), which never touches
    // textContent. Read those rules too (only present on emotion-touched <style>s;
    // __sheet is undefined otherwise, so plain stylesheets pay nothing here).
    const sheet = styles[i].__sheet;
    if (sheet) for (let k = 0; k < sheet.cssRules.length; k++) order = parseStylesheet(sheet.cssRules[k].cssText, order, rules);
  }
  return rules;
}

// `scope` is the Document (light DOM) or a ShadowRoot (encapsulated). Both hold
// their own __styleIndex; the version key is the Document version (shadow style
// mutations bump it too), so either cache auto-invalidates on any mutation.
function getIndex(scope, v) {
  const cached = scope.__styleIndex;
  if (cached && cached.v === v) return cached.rules;
  const rules = buildIndex(scope);
  scope.__styleIndex = { v, rules };
  return rules;
}

const HOST_RE = /^:host(?:\((.*)\))?$/;        // :host or :host(sel)
const SLOTTED_RE = /::slotted\(([^)]*)\)/;      // ::slotted(sel)

// Collect rules from one index that apply to `el` under a given `kind`:
//  'normal'  — el matched against the selector (skips :host/::slotted rules)
//  'host'    — el is a shadow host; match the inner of a :host[(sel)] rule
//  'slotted' — el is a slotted light node assigned to `slot`; match ::slotted() rules
// Only called from getComputedStyle (test-time); the kind-dispatch is hoisted out
// of the per-rule loop so each branch has a cc well under the gate.
function collectMatched(el, rules, kind, into, slot) {
  if (kind === 'normal') collectNormal(el, rules, into);
  else if (kind === 'host') collectHost(el, rules, into);
  else collectSlotted(el, rules, into, slot);
}
function collectNormal(el, rules, into) {
  for (let i = 0; i < rules.length; i++) {
    const r = rules[i];
    const sel = r.selector;
    if (HOST_RE.test(sel) || SLOTTED_RE.test(sel)) continue; // shadow-only selectors never match plain elements
    try { if (matchesSelector(el, sel, null)) into.push(r); } catch { /* unsupported → skip */ }
  }
}
function collectHost(el, rules, into) {
  for (let i = 0; i < rules.length; i++) {
    const r = rules[i];
    const hostM = HOST_RE.exec(r.selector);
    if (!hostM) continue;
    const inner = hostM[1];
    if (inner === undefined) { into.push(r); continue; }
    try { if (matchesSelector(el, inner.trim(), null)) into.push(r); } catch { /* skip */ }
  }
}
function collectSlotted(el, rules, into, slot) {
  for (let i = 0; i < rules.length; i++) {
    const r = rules[i];
    if (SLOTTED_RE.test(r.selector) && matchesSlotted(el, slot, r.selector)) into.push(r);
  }
}

// Inheritable properties we propagate down the flattened tree (curated; matches
// the common inherited set). Honest partial: only these inherit. Covers both
// light-DOM "CSS globals" (a rule on html/body cascades to descendants) and
// crossing the shadow host boundary into shadow content.
const INHERITED = new Set([
  'color', 'cursor', 'direction', 'font', 'font-family', 'font-size', 'font-style',
  'font-variant', 'font-weight', 'letter-spacing', 'line-height', 'list-style',
  'list-style-type', 'text-align', 'text-indent', 'text-transform', 'visibility',
  'white-space', 'word-spacing', 'quotes',
]);

// Flattened-tree parent for inheritance: the DOM parent, hopping shadow-root→host
// at the boundary; null if there is no element parent.
function flattenedParent(el) {
  const p = el.parentNode;
  if (!p) return null;
  if (p.__isShadowRoot) return p.host;
  return p.nodeType === 1 ? p : null;
}

function applyMatched(matched, out) {
  matched.sort((x, y) => compareSpecificity(x.spec, y.spec) || x.order - y.order);
  for (const r of matched) for (const [k, val] of r.decls) out.set(k, val);
}

function resolveValue(map, prop) {
  let v = map.get(prop);
  if (v === undefined) {
    const sh = SHORTHAND_OF[prop];
    if (sh) { const s = map.get(sh); if (s !== undefined && !/\s/.test(s.trim())) v = s; }
  }
  return v;
}

function formatValue(v, prop) {
  if (v === '0' && LENGTH_PROPS.has(prop)) return '0px';
  if (prop === 'font-family') return v.replace(/\s*,\s*/g, ', ');
  if (COLOR_PROPS.has(prop)) { const c = canonicalizeColor(v, true); if (c) return c; }
  return v;
}

function lookup(map, prop) {
  const v = resolveValue(map, prop);
  if (v === undefined) return '';
  return formatValue(v, prop);
}

function makeProxy(map, v) {
  return new Proxy({}, {
    get(_t, key) {
      if (key === '__v') return v;
      if (key === '__honest') return 'computed style resolves injected <style> + inline; no layout/@media/state';
      if (key === 'getPropertyValue') return (p) => lookup(map, String(p).toLowerCase());
      if (key === 'getPropertyPriority') return () => '';
      if (key === 'length') return map.size;
      if (key === 'item') return (i) => [...map.keys()][i] ?? '';
      if (key === Symbol.iterator) { const ks = [...map.keys()]; return ks[Symbol.iterator].bind(ks); }
      if (typeof key !== 'string') return undefined;
      return lookup(map, kebab(key));
    },
  });
}

// Encapsulation: an element inside a shadow tree resolves against that shadow root's own
// <style> rules, not the document's (and vice-versa). Gated on __hasShadow so the
// no-shadow path keeps resolving against doc.
function styleScope(doc, el) {
  if (!doc.__hasShadow) return doc;
  const root = el.getRootNode && el.getRootNode();
  return root && root.__isShadowRoot ? root : doc;
}
// The shadow overlays (only once the document has a shadow root).
function collectShadowMatched(el, v, matched) {
  // shadow host: overlay :host rules from its OWN shadow root's stylesheet
  if (el.__shadow) collectMatched(el, getIndex(el.__shadow, v), 'host', matched);
  // slotted light node: overlay ::slotted rules from the slot's shadow root
  const slot = el.assignedSlot;
  if (slot) { const sr = slot.getRootNode(); if (sr.__isShadowRoot) collectMatched(el, getIndex(sr, v), 'slotted', matched, slot); }
}
// The unset INHERITED properties of `map` from the parent's computed style `ps`.
function inheritFrom(map, ps) {
  for (const prop of INHERITED) {
    if (!map.has(prop)) { const pv = ps.getPropertyValue(prop); if (pv) map.set(prop, pv); }
  }
}

function resolveCascade(el, doc, v, gcs) {
  const map = new Map();
  const matched = [];
  collectMatched(el, getIndex(styleScope(doc, el), v), 'normal', matched);
  if (doc.__hasShadow) collectShadowMatched(el, v, matched);
  applyMatched(matched, map);
  const inline = el.getAttribute && el.getAttribute('style');
  if (inline) parseDecls(inline, map);
  const parent = flattenedParent(el);
  if (parent) inheritFrom(map, gcs(parent));
  return map;
}

function sameComputedState(cached, document, version, state) {
  return cached && cached.document === document && cached.version === version && cached.state === state;
}

// getComputedStyle(el): resolves cascade, memoized per element on the current
// Document.__version and the private CSS checkpoint. Dirty form state/focus
// does not advance the broad DOM version; arm tracking only when styles are read.
export function makeGetComputedStyle() {
  const gcs = (el) => {
    if (!el) return makeProxy(new Map(), -1);
    const doc = el.ownerDocument;
    const v = doc ? (doc.__version || 0) : 0;
    const state = doc ? ensureCssState(doc) : null;
    const cached = computedStyleGet(el);
    if (sameComputedState(cached, doc, v, state)) return cached.proxy;

    const map = doc ? resolveCascade(el, doc, v, gcs) : new Map();
    const proxy = makeProxy(map, v);
    computedStyleSet(el, {document: doc, version: v, state, proxy});
    return proxy;
  };
  return gcs;
}
