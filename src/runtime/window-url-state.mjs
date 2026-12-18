// Window-owned URL records never store caller-provided readers.
import {initialLocationURL, resolveInitialLocationURL, readLocationURL} from './navigation.mjs';
const records = new WeakMap(), tokens = new WeakMap();
let pendingCount=0;
const weakGet = WeakMap.prototype.get, weakSet = WeakMap.prototype.set, apply = Reflect.apply, freeze = Object.freeze;
export function createWindowURLState(document, url, previousToken) {
  const previous = apply(weakGet, records, [document]);
  if (previous && apply(weakGet, tokens, [previousToken]) !== previous) throw new TypeError('Window URL state already exists');
  const initial=typeof url==='string' ? initialLocationURL(url) : undefined;
  const token = freeze({}), state = {__proto__:null, initial, pending:initial===undefined, raw:url, resolving:false, document, location:null};
  if(previous?.pending) pendingCount--;
  if(state.pending) pendingCount++;
  apply(weakSet, records, [document, state]); apply(weakSet, tokens, [token, state]);
  return token;
}
export function setWindowURLLocation(token, location) {
  const state = apply(weakGet, tokens, [token]);
  if (!state || (location !== null && typeof readLocationURL(location) !== 'string')) throw new TypeError('Invalid window URL state');
  state.location = location;
}
export function readWindowDocumentURL(document) {
  const state = apply(weakGet, records, [document]);
  return state ? state.location === null ? state.initial : readLocationURL(state.location) : 'about:blank';
}

function resolveState(state) {
  if(!state) return 'about:blank';
  if(state.location!==null) return readLocationURL(state.location);
  if(typeof state.initial==='string') return state.initial;
  if(state.resolving) throw new TypeError('Document URL resolution reentered');
  const current=apply(weakGet,records,[state.document]);
  state.resolving=true;
  try {
    const value=resolveInitialLocationURL(state.raw);
    if(apply(weakGet,records,[state.document])!==current) throw new TypeError('Window URL state changed during conversion');
    state.initial=value; state.raw=value;
    if(state.pending) { state.pending=false; if(current===state) pendingCount--; }
    return value;
  } finally { state.resolving=false; }
}
export function resolveWindowDocumentURL(document) { return resolveState(apply(weakGet,records,[document])); }
export function resolveWindowURLToken(token) {
  const state=apply(weakGet,tokens,[token]);
  if(!state) throw new TypeError('Invalid window URL state');
  return resolveState(state);
}

// Collected unresolved documents may keep this true, which only adds checks.
export function anyPendingWindowDocumentURL() { return pendingCount!==0; }
