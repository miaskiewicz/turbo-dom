import { isCssHostProxy } from './css-host-identity.mjs';
// Opt-in connected-document CSS checkpoints. The broad DOM version remains the
// query/provenance authority; this records only audited mutation notifications.
// Mutable legacy media arrays/foreign records still require source fingerprints;
// viewport, compatibility and provider stamps remain independent.
const freezeCss = Object.freeze;
const cssArray = Array.isArray;
const cssInteger = Number.isSafeInteger;
const states = new WeakMap();
const stateGet = states.get.bind(states);
const stateHas = states.has.bind(states);
const stateSet = states.set.bind(states);
let armDocument = null;
let focusStatus = null;
let readParent = null;
let readOwner = null;
let readKids = null;
let readIndex = null;
let readCacheEntry = null;
let readVersion = null;
let readShadowHost = null;
let trackingStarted = false;
let cssSourceStamp = freezeCss({});
let cssSourceObserved = true;

// Installed once by Document static initialization. A hostile preload can only
// make that initialization fail; it cannot replace the genuine arm-only hook.
export function installCssTrackingArm(arm, focus, parent, owner, kids, index, cache, version, shadowHost) {
  if (armDocument !== null) throw new TypeError('turbo-dom: CSS document tracking is already initialized');
  armDocument = arm;
  focusStatus = focus;
  readParent = parent;
  readOwner = owner;
  readKids = kids;
  readIndex = index;
  readCacheEntry = cache;
  readVersion = version;
  readShadowHost = shadowHost;
}
const UNKNOWN = Symbol('unknown CSS ownership');
function versionOf(document) { try { const value = readVersion ? readVersion(document) : undefined; return cssInteger(value) && value >= 0 ? value : UNKNOWN; } catch { return UNKNOWN; } }
const CONNECTED = Symbol('connected CSS ownership');
const DETACHED = Symbol('detached CSS ownership');
const descriptorOf = Object.getOwnPropertyDescriptor;

function ownershipReader(name) {
  switch (name) {
    case 'parentNode': return readParent;
    case 'ownerDocument': return readOwner;
    case '__kids': return readKids;
    case '__idx': return readIndex;
    default: return null;
  }
}
function ownValue(object, name, missing = UNKNOWN) {
  const read = ownershipReader(name);
  if (read) {
    try { return read(object); } catch { return UNKNOWN; }
  }
  // Exotic reflection cannot certify a cache proof. No public connection getter
  // is invoked, and an optional proof failure must not change DOM mutator errors.
  try {
    const descriptor = descriptorOf(object, name);
    if (descriptor === undefined) return missing;
    return 'value' in descriptor ? descriptor.value : UNKNOWN;
  } catch {
    return UNKNOWN;
  }
}

// This is a runtime fact, not activeElement's unfocused body fallback. Unknown
// native ownership/descriptor state stays distinct from a known absence of focus.
export function cssFocusTarget(document) {
  const focused = focusStatus ? focusStatus(document) : undefined;
  if (focused !== true) return focused === false ? null : undefined;
  const target = ownValue(document, '__active');
  return target === null || typeof target === 'object' ? target : undefined;
}

function currentIndex(node, document) {
  const index = ownValue(node, '__idx');
  if (typeof index !== 'number') return UNKNOWN;
  if (index < 0) return index;
  try { const field = readCacheEntry && readCacheEntry(document, index); return field && 'value' in field && field.value === node ? index : UNKNOWN; } catch { return UNKNOWN; }
}

function childEdge(parent, node) {
  const children = ownValue(parent, '__kids');
  if (!cssArray(children)) return false;
  const length = ownValue(children, 'length');
  if (!cssInteger(length)) return false;
  for (let index = 0; index < length; index++) {
    const child = ownValue(children, String(index));
    if (child === UNKNOWN) return false;
    if (child === node) return true;
  }
  return false;
}

function validShadowHost(host, node) {
  try { if (isCssHostProxy(host)) return false; } catch { return false; }
  return ownValue(host, '__shadow') === node;
}
function rootEdge(node, index, strict) {
  const shadow = ownValue(node, '__isShadowRoot', false);
  if (shadow === UNKNOWN) return UNKNOWN;
  if (!shadow) return index < 0 ? DETACHED : UNKNOWN;
  if(descriptorOf(node,'host'))return UNKNOWN;
  const host = readShadowHost ? readShadowHost(node) : UNKNOWN;
  if (strict && !validShadowHost(host, node)) return UNKNOWN;
  return host;
}

function nextNode(node, document, strict) {
  if (node === document) return CONNECTED;
  if (ownValue(node, 'ownerDocument') !== document) return UNKNOWN;
  const index = currentIndex(node, document);
  if (index === UNKNOWN) return UNKNOWN;
  const parent = ownValue(node, 'parentNode');
  if (parent === UNKNOWN) return UNKNOWN;
  if (parent === null) return rootEdge(node, index, strict);
  if (strict && !childEdge(parent, node)) return UNKNOWN;
  return parent;
}

function connection(node, document, strict) {
  // Brent's cycle check visits the ordinary parent chain once without retaining
  // a per-node ownership mirror or allocating a traversal set.
  let anchor = node,
    span = 1,
    distance = 0;
  for (;;) {
    node = nextNode(node, document, strict);
    if (typeof node === 'symbol') return node;
    if (node === anchor) return UNKNOWN;
    distance++;
    if (distance === span) {
      anchor = node;
      span *= 2;
      distance = 0;
    }
  }
}

function advance(state, document, structural = true) {
  // Only returned checkpoints can be held by caches. Coalesce writes until the
  // next observed checkpoint, while retaining a separate CSS-source component.
  if (structural && !state.structureDirty) state.structure = freezeCss({});
  if (structural) state.structureDirty = true;
  state.token = null;
  state.version = versionOf(document);
  state.cssSourceStamp = cssSourceStamp;
}

// CSSOM edits may have unknown/shared owners. A global source stamp avoids new
// owner getters or an owner registry; unrelated documents may conservatively miss.
export function noteCssSourceChange() {
  if (!trackingStarted || !cssSourceObserved) return;
  cssSourceStamp = freezeCss({});
  cssSourceObserved = false;
}

export function ensureCssState(document) {
  if (!stateHas(document)) {
    if (armDocument === null) return null;
    armDocument(document);
    stateSet(document, {
      version: versionOf(document),
      token: null,
      structure: freezeCss({}),
      structureDirty: false,
      cssSourceStamp,
    });
    trackingStarted = true;
  }
  return cssStateSnapshot(document);
}

// A target outside the current connected tree receives no checkpoint. It must
// resolve without connected-world reuse unless independent target/state stamps
// establish validity. A full DOM version alone cannot certify dirty form state.
export function cssStateSnapshot(document, target = document) {
  const state = stateGet(document);
  if (!state) return null;
  const version = versionOf(document);
  if (version === UNKNOWN) { advance(state, document); return null; }
  if (state.version !== version) advance(state, document);
  else if (state.cssSourceStamp !== cssSourceStamp) advance(state, document, false);
  if (connection(target, document, true) !== CONNECTED) return null;
  if (state.token === null) state.token = freezeCss({ structure: state.structure, cssSource: state.cssSourceStamp });
  cssSourceObserved = true;
  state.structureDirty = false;
  return state.token;
}

// Called AFTER the original broad-version update, with its exact prior value.
export function noteCssMutation(document, target, previousVersion) {
  const state = stateGet(document);
  if (!state) return;
  if (state.version !== previousVersion || connection(target, document, false) !== DETACHED) advance(state, document);
  state.version = versionOf(document);
}

// Dirty form state, focus, composition, adoption and document replacement can
// affect style without changing the existing broad version. Be conservative.
export function noteCssStateChange(document) {
  const state = stateGet(document);
  if (state) advance(state, document);
}
