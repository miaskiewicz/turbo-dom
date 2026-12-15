import { readParserCssOrigin } from './parser.mjs';
import { normalizedParserOrigin, parserDecoderSafe } from './parser-origin.mjs';
const cssNormalizedOrigins = new WeakMap();
const cssApply = Reflect.apply, cssGet = WeakMap.prototype.get, cssSet = WeakMap.prototype.set;
const cssDescriptor = Object.getOwnPropertyDescriptor, cssOwn = Object.hasOwn;
function cssInputOrigin(soa){return cssApply(cssGet,cssNormalizedOrigins,[soa])??readParserCssOrigin(soa);}
function cssDecodeOriginSafe(origin){
 const field=cssDescriptor(origin,'decodeSafe');
 return !!field&&cssOwn(field,'value')&&typeof field.value==='function'&&cssApply(field.value,origin,[])&&parserDecoderSafe({cachedTextCodecs:true});
}
function cssDecodeEntry(soa){
 const origin=cssInputOrigin(soa);
 if(!origin||!origin.valid()||!origin.matches())return null;
 return cssDecodeOriginSafe(origin)?origin:null;
}
function cssBufferField(value,name,expected,reason){
 const field=cssDescriptor(value,name);
 if(!field||!cssOwn(field,'value')||field.value!==expected)cssBufferUnavailable(reason);
}
function cssReadInput(value,input){
 if(!input||!input.valid()||!input.matches())cssBufferUnavailable('unknown or changed parser origin');
 cssBufferField(value,'soa',input.soa,'replaced source');
 cssBufferField(value,'length',input.length,'changed length');
 return input;
}
let cssBufferReader;
export class CssNativeBufferUnavailable extends Error { constructor(reason) { super(`turbo-dom: native CSS buffer ${reason}`); this.name = 'CssNativeBufferUnavailable'; } }
function cssBufferUnavailable(reason) { throw new CssNativeBufferUnavailable(reason); }
export function readNativeCssBuffer(buffer) { return cssBufferReader(buffer); }
// SoA buffer accessor. Reads tree structure straight from the typed arrays the
// native parser produced — no node objects allocated until something asks.

const NS_SHORT = ['', 'svg', 'math'];

// Parser metadata is optional for older injected bindings. Read only an own
// data field so compatibility lookup cannot introduce an author accessor call.
export function parsedCompatibilityMode(soa) {
  const field = cssDescriptor(soa, 'compatMode');
  return field && cssOwn(field, 'value') && field.value === 'BackCompat' ? 'BackCompat' : 'CSS1Compat';
}

// Inflate the packed byte blob into named typed-array views (zero-copy).
// Mirrors the column order in lib.rs JsSoa::from. One ArrayBuffer, ~13 views.
// Exported so the parse cache can unpack ONCE per HTML (the views are read-only
// over the shared immutable buffer) instead of re-unpacking per Document.
export function unpack(soa) {
  const origin = cssDecodeEntry(soa);
  const u8 = soa.packed, ab = u8.buffer, base = u8.byteOffset, n = soa.n, m = soa.m;
  let off = base;
  const i32 = () => { const a = new Int32Array(ab, off, n); off += n * 4; return a; };
  const u32n = () => { const a = new Uint32Array(ab, off, n); off += n * 4; return a; };
  const u32m = () => { const a = new Uint32Array(ab, off, m); off += m * 4; return a; };
  const tagId = u32n(), parent = i32(), firstChild = i32(), nextSib = i32(),
    textId = i32(), pubId = i32(), sysId = i32(), attrStart = i32();
  const attrNameId = u32m(), attrValueId = u32m(), attrPrefixId = u32m();
  const attrCount = new Uint32Array(ab, off, n); off += n * 4;
  const nodeType = new Uint8Array(ab, off, n); off += n;
  const ns = new Uint8Array(ab, off, n); off += n;
  // Decode the five string tables from the raw byte blob (one pass per string),
  // done ONCE here per cached parse. The native side ships bytes with no per-string
  // napi UTF-8→UTF-16 conversion; the accessors below read plain arrays (hot path
  // unchanged). meta = [5 counts, then every string's byte length in table order].
  const meta = soa.strMeta, blob = soa.strBlob;
  let mi = 5, bo = 0;
  const table = (count) => {
    const arr = new Array(count);
    for (let k = 0; k < count; k++) {
      const len = meta[mi++];
      arr[k] = len === 0 ? '' : STR_DECODER.decode(blob.subarray(bo, bo + len));
      bo += len;
    }
    return arr;
  };
  const tagNames = table(meta[0]), attrNames = table(meta[1]), attrPrefixes = table(meta[2]),
    attrValues = table(meta[3]), strings = table(meta[4]);
  const result = {
    compatMode: parsedCompatibilityMode(soa),
    nodeType, ns, tagId, parent, firstChild, nextSib, textId, pubId, sysId,
    attrStart, attrCount, attrNameId, attrValueId, attrPrefixId,
    tagNames, attrNames, attrPrefixes, attrValues, strings,
  };
  if (origin && cssDecodeOriginSafe(origin)) {
    const normalized = normalizedParserOrigin(result, origin);
    if (normalized) cssApply(cssSet, cssNormalizedOrigins, [result, normalized]);
  }
  return result;
}
// Decode the UTF-8 string blob. Prefer the platform TextDecoder (Node/browser);
// fall back to a tiny inline UTF-8 decoder so turbo-dom loads in a bare V8 with no
// web-platform globals (the native/Node path keeps using the real TextDecoder —
// this branch is never taken there).
export function utf8Decode(bytes) {
  let out = '', i = 0;
  const n = bytes.length;
  while (i < n) {
    const c = bytes[i++];
    if (c < 0x80) out += String.fromCharCode(c);
    else if (c < 0xe0) out += String.fromCharCode(((c & 0x1f) << 6) | (bytes[i++] & 0x3f));
    else if (c < 0xf0) out += String.fromCharCode(((c & 0x0f) << 12) | ((bytes[i++] & 0x3f) << 6) | (bytes[i++] & 0x3f));
    else {
      let cp = ((c & 0x07) << 18) | ((bytes[i++] & 0x3f) << 12) | ((bytes[i++] & 0x3f) << 6) | (bytes[i++] & 0x3f);
      cp -= 0x10000;
      out += String.fromCharCode(0xd800 + (cp >> 10), 0xdc00 + (cp & 0x3ff));
    }
  }
  return out;
}
// Each table entry is a string, so a leading U+FEFF is content, not a byte-order mark.
function stringDecoder() {
  if (typeof TextDecoder !== 'undefined') {
    try {
      const decoder = new TextDecoder('utf-8', {ignoreBOM: true});
      if (decoder.decode(new Uint8Array([0xef, 0xbb, 0xbf, 0x61])) === '\ufeffa') return decoder;
    } catch { /* Use the internal decoder when the host lacks this option. */ }
  }
  return {decode: utf8Decode};
}
const STR_DECODER = stringDecoder();

export class Buffer {
  #cssInput;
  static {
    cssBufferReader = value => {
      if (value === null || typeof value !== 'object' || !(#cssInput in value)) cssBufferUnavailable('foreign receiver');
      return cssReadInput(value,value.#cssInput);
    };
  }
  constructor(soa) {
    const entry=cssInputOrigin(soa);
    if(entry)entry.matches();
    this.soa = soa.packed ? unpack(soa) : soa;
    this.length = this.soa.nodeType.length;
    const origin = readParserCssOrigin(this.soa);
    this.#cssInput = cssApply(cssGet, cssNormalizedOrigins, [this.soa]) ?? (origin ? normalizedParserOrigin(this.soa, origin) : null);
  }
  nodeType(i) { return this.soa.nodeType[i]; }
  ns(i) { return NS_SHORT[this.soa.ns[i]] || ''; }
  tagName(i) { return this.soa.tagNames[this.soa.tagId[i]]; }
  firstChild(i) { return this.soa.firstChild[i]; }
  nextSib(i) { return this.soa.nextSib[i]; }
  text(i) { const t = this.soa.textId[i]; return t < 0 ? '' : this.soa.strings[t]; }
  publicId(i) { const t = this.soa.pubId[i]; return t < 0 ? '' : this.soa.strings[t]; }
  systemId(i) { const t = this.soa.sysId[i]; return t < 0 ? '' : this.soa.strings[t]; }
  // Read a single attr value / presence straight from the columns — no array,
  // no {name,value,prefix} objects. The hot read path (selectors hammer
  // getAttribute('class')/('id')) never materializes the attr list.
  attrGetPlain(i, name) {
    const start = this.soa.attrStart[i];
    if (start < 0) return null;
    const {attrCount, attrNameId, attrNames, attrValueId, attrValues, attrPrefixId, attrPrefixes} = this.soa;
    for (let k = 0; k < attrCount[i]; k++) {
      const at = start + k;
      if (attrNames[attrNameId[at]] === name && !attrPrefixes[attrPrefixId[at]]) return attrValues[attrValueId[at]];
    }
    return null;
  }
  attrGet(i, name) {
    const start = this.soa.attrStart[i];
    if (start < 0) return null;
    const count = this.soa.attrCount[i];
    const { attrNameId, attrNames, attrValueId, attrValues } = this.soa;
    for (let k = 0; k < count; k++) if (attrNames[attrNameId[start + k]] === name) return attrValues[attrValueId[start + k]];
    return null;
  }
  attrHas(i, name) {
    const start = this.soa.attrStart[i];
    if (start < 0) return false;
    const count = this.soa.attrCount[i];
    const { attrNameId, attrNames } = this.soa;
    for (let k = 0; k < count; k++) if (attrNames[attrNameId[start + k]] === name) return true;
    return false;
  }
  attrs(i) {
    const start = this.soa.attrStart[i];
    if (start < 0) return [];
    const count = this.soa.attrCount[i];
    const out = new Array(count);
    const { attrNameId, attrNames, attrValueId, attrValues, attrPrefixId, attrPrefixes } = this.soa;
    for (let k = 0; k < count; k++) {
      out[k] = {
        name: attrNames[attrNameId[start + k]],
        value: attrValues[attrValueId[start + k]],
        prefix: attrPrefixes[attrPrefixId[start + k]] || '',
      };
    }
    return out;
  }
}
