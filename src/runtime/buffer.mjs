import { readParserCssOrigin } from './parser.mjs';
import { normalizedParserOrigin, parserDecoderSafe } from './parser-origin.mjs';
const cssNormalizedOrigins = new WeakMap();
const cssApply = Reflect.apply, cssGet = WeakMap.prototype.get, cssSet = WeakMap.prototype.set;
const cssDescriptor = Object.getOwnPropertyDescriptor, cssOwn = Object.hasOwn, cssDefine = Object.defineProperty;
const bufferArray = Array.isArray, bufferArrayCtor = Array, bufferArrayPrototype = Array.prototype, bufferView = ArrayBuffer.isView, bufferInteger = Number.isSafeInteger, bufferSetPrototype = Object.setPrototypeOf;
const bufferU8 = Uint8Array, bufferU32 = Uint32Array, bufferI32 = Int32Array;
const bufferTypedPrototype = Object.getPrototypeOf(Uint8Array.prototype);
const bufferTypedLength = cssDescriptor(bufferTypedPrototype, 'length').get;
const bufferTypedTag = cssDescriptor(bufferTypedPrototype, Symbol.toStringTag).get, bufferTypedSet = bufferTypedPrototype.set;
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
    const arr = new bufferArrayCtor(count);
    bufferSetPrototype(arr, null);
    for (let k = 0; k < count; k++) {
      const len = meta[mi++];
      arr[k] = len === 0 ? '' : STR_DECODER.decode(blob.subarray(bo, bo + len));
      bo += len;
    }
    bufferSetPrototype(arr, bufferArrayPrototype);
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

const bufferInvalidCell = Symbol('invalid parser cell');
const maxBaseSummaryNodes = 1_000_000;
function privateColumnLength(column) { return bufferView(column) ? cssApply(bufferTypedLength, column, []) : column.length; }
function unpackedBufferTable(table) {
  const result = [];
  bufferSetPrototype(result, null);
  for (let i=0; i<table.length; i++) result[i] = typeof table[i] === 'string' ? table[i] : bufferInvalidCell;
  return result;
}
function validBaseKind(kind) {return kind===3||kind===4||kind===7||kind===8||kind===9||kind===10||kind===11;}
function invalidBaseNames(names,kinds,ids,count) {
  if(!ids||privateColumnLength(ids)<count)return true;
  for(let i=0;i<count;i++) {
    const kind=kinds[i];
    if(kind===1) {const id=ids[i];if(!bufferInteger(id)||id<0||id>=names.length)return true;}
    else if(!validBaseKind(kind))return true;
  }
  return false;
}
function missingBaseEdges(parents,first,next,count) {
  return !parents||!first||!next||privateColumnLength(parents)<count||privateColumnLength(first)<count||privateColumnLength(next)<count;
}
function invalidBaseIndex(index,count) {return !bufferInteger(index)||index < -1||index>=count;}
function baseLeafKind(kind) {return kind===3||kind===4||kind===7||kind===8||kind===10;}
function invalidBaseChildren(index,child,parents,next,seen,count) {
  while(child!==-1) {
    if(!bufferInteger(child)||child<0||child>=count||seen[child]||parents[child]!==index)return true;
    seen[child]=1;child=next[child];
  }
  return false;
}
function invalidBaseEdges(kinds,parents,first,next,seen,count) {
  for(let i=0;i<count;i++) {
    const parent=parents[i],sibling=next[i];
    if(invalidBaseIndex(parent,count)||invalidBaseIndex(sibling,count)||(parent===-1&&sibling!==-1))return true;
    const child=first[i],kind=kinds[i];
    if(baseLeafKind(kind)&&child!==-1)return true;
    if(invalidBaseChildren(i,child,parents,next,seen,count))return true;
  }
  return false;
}
function cyclicBaseParents(parents,seen,count) {
  for(let i=0;i<count;i++)seen[i]=0;
  for(let i=0;i<count;i++) {
    let node=i;
    while(node!==-1&&seen[node]===0){seen[node]=1;node=parents[node];}
    if(node!==-1&&seen[node]===1)return true;
    node=i;
    while(node!==-1&&seen[node]===1){seen[node]=2;node=parents[node];}
  }
  return false;
}
function invalidBaseSummary(columns,count) {
  const names=columns.tagNames,kinds=columns.nodeType,ids=columns.tagId;
  if(count>maxBaseSummaryNodes)return true;
  if(invalidBaseNames(names,kinds,ids,count))return true;
  const parents=columns.parent,first=columns.firstChild,next=columns.nextSib;
  if(missingBaseEdges(parents,first,next,count))return true;
  let seen;
  try {seen=new bufferU8(count);}catch{return true;}
  if(invalidBaseEdges(kinds,parents,first,next,seen,count))return true;
  for(let i=0;i<count;i++)if(parents[i]!==-1&&!seen[i])return true;
  return cyclicBaseParents(parents,seen,count);
}
function privateBufferTable(table, freshlyUnpacked) {
  if (!bufferArray(table)) return null;
  if (freshlyUnpacked) {
    // These arrays were created inside unpack and cannot have escaped: their
    // indices were written with a null prototype before being returned here.
    return unpackedBufferTable(table);
  }
  const length = cssDescriptor(table, 'length');
  if (!length || !cssOwn(length, 'value')) return null;
  const result = [];
  for (let i=0; i<length.value; i++) {
    const field = cssDescriptor(table, i);
    const value = field && cssOwn(field, 'value') && typeof field.value === 'string' ? field.value : bufferInvalidCell;
    cssDefine(result, i, {__proto__:null, value, writable:true, enumerable:true, configurable:true});
  }
  return result;
}
function parserColumnLength(column,typed) {
  let length;
  if (typed) {
    try { length = cssApply(bufferTypedLength, column, []); } catch { throw new TypeError('Invalid parser column length'); }
  } else {
    if (!bufferArray(column)) return null;
    const descriptor = cssDescriptor(column, 'length');
    if (!descriptor || !cssOwn(descriptor, 'value')) return null;
    length = descriptor.value;
  }
  return length;
}
function copyTypedColumn(column,Constructor,result,length) {
  const expected = Constructor === bufferU8 ? 'Uint8Array' : Constructor === bufferU32 ? 'Uint32Array' : 'Int32Array';
  // Same-kind typed arrays copy through captured intrinsics without coercion.
  // A detached or out-of-bounds zero-length input needs no read.
  if (cssApply(bufferTypedTag, column, []) === expected) {
    if (length !== 0) cssApply(bufferTypedSet, result, [column]);
    return true;
  }
  return false;
}
function fitsTypedColumn(result,index,value) {return bufferInteger(value)&&(result[index]=value)===value&&result[index]===value;}
function columnCell(column,index,typed) {
  const field=typed?null:cssDescriptor(column,index);
  return typed?column[index]:field&&cssOwn(field,'value')?field.value:bufferInvalidCell;
}
function copyColumnCells(column,result,typed,length) {
  for (let i=0; i<length; i++) {
    const value=columnCell(column,i,typed);
    if (typed && !fitsTypedColumn(result,i,value)) {
      const fallback = []; bufferSetPrototype(fallback, null);
      for (let j=0; j<i; j++) fallback[j] = result[j];
      result = fallback; typed = false;
    }
    if (!typed) result[i] = value;
  }
  return result;
}
function privateBufferColumn(column, Constructor) {
  let typed=bufferView(column);
  const length=parserColumnLength(column,typed);
  if(length===null)return null;
  let result = typed ? new Constructor(length) : [];
  if(typed) {if(copyTypedColumn(column,Constructor,result,length))return result;}
  else bufferSetPrototype(result,null);
  return copyColumnCells(column,result,typed,length);
}

function bufferTableValue(table, index) {
  if (!table) throw new TypeError('Invalid parser table');
  if (!bufferInteger(index) || index < 0 || index >= table.length) return undefined;
  const value = table[index];
  if (value === bufferInvalidCell) throw new TypeError('Invalid parser table cell');
  return value;
}
function bufferAttributeValue(table, index) {
  const value = bufferTableValue(table, index);
  if (typeof value !== 'string') throw new TypeError('Invalid parser attribute index');
  return value;
}
function bufferAttributeRange(columns, i) {
  if (!columns.attrStart) throw new TypeError('Invalid parser attribute columns');
  const start = columns.attrStart[i];
  if (!bufferInteger(start)) throw new TypeError('Invalid parser attribute range');
  if (start < 0) return null;
  if (!columns.attrCount) throw new TypeError('Invalid parser attribute columns');
  const count = columns.attrCount[i];
  if (!bufferInteger(count) || count < 0) throw new TypeError('Invalid parser attribute range');
  return {start, count};
}
function bufferAttributeIndex(column, index) {
  if (!column || !bufferInteger(index) || index < 0 || index >= column.length) throw new TypeError('Invalid parser attribute range');
  const value = column[index];
  if (!bufferInteger(value) || value < 0) throw new TypeError('Invalid parser attribute index');
  return value;
}

export class Buffer {
  #cssInput;
  #soa;
  #columns;
  #nodeCount;
  #mayHaveBase;
  #mayHaveBaseName;
  static {
    cssBufferReader = value => {
      if (value === null || typeof value !== 'object' || !(#cssInput in value)) cssBufferUnavailable('foreign receiver');
      return cssReadInput(value,value.#cssInput);
    };
  }
  constructor(soa) {
    const entry=cssInputOrigin(soa);
    if(entry)entry.matches();
    const freshlyUnpacked = !!soa.packed;
    this.#soa = freshlyUnpacked ? unpack(soa) : soa;
    cssDefine(this, 'soa', {__proto__:null, value:this.#soa, writable:true, enumerable:true, configurable:true});
    const source = this.#soa;
    this.#columns = {nodeType:privateBufferColumn(source.nodeType, bufferU8), ns:privateBufferColumn(source.ns, bufferU8), tagId:privateBufferColumn(source.tagId, bufferU32), tagNames:privateBufferTable(source.tagNames, freshlyUnpacked),
      parent:source.parent === undefined ? null : privateBufferColumn(source.parent, bufferI32),
      firstChild:privateBufferColumn(source.firstChild, bufferI32), nextSib:privateBufferColumn(source.nextSib, bufferI32), textId:privateBufferColumn(source.textId, bufferI32), strings:privateBufferTable(source.strings, freshlyUnpacked), pubId:privateBufferColumn(source.pubId, bufferI32), sysId:privateBufferColumn(source.sysId, bufferI32),
      attrStart:privateBufferColumn(source.attrStart, bufferI32), attrCount:privateBufferColumn(source.attrCount, bufferU32), attrNameId:privateBufferColumn(source.attrNameId, bufferU32), attrNames:privateBufferTable(source.attrNames, freshlyUnpacked),
      attrValueId:privateBufferColumn(source.attrValueId, bufferU32), attrValues:privateBufferTable(source.attrValues, freshlyUnpacked), attrPrefixId:privateBufferColumn(source.attrPrefixId, bufferU32), attrPrefixes:privateBufferTable(source.attrPrefixes, freshlyUnpacked)};
    if (!this.#columns.nodeType) throw new TypeError('Invalid parser column');
    this.#nodeCount = privateColumnLength(this.#columns.nodeType);
    if (!bufferInteger(this.#nodeCount) || this.#nodeCount < 0) throw new TypeError('Invalid parser column length');
    this.length = this.#nodeCount;
    const origin = readParserCssOrigin(this.#soa);
    this.#cssInput = cssApply(cssGet, cssNormalizedOrigins, [this.#soa]) ?? (origin ? normalizedParserOrigin(this.#soa, origin) : null);
  }
  #baseNamesMayContainBase() {
    if (this.#mayHaveBaseName !== undefined) return this.#mayHaveBaseName;
    const names = this.#columns.tagNames;
    if (!names) return (this.#mayHaveBaseName = true);
    for (let i = 0; i < names.length; i++) {
      const name = names[i];
      if (typeof name !== 'string' || name === 'base') return (this.#mayHaveBaseName = true);
    }
    return (this.#mayHaveBaseName = false);
  }
  mayHaveBaseName() { return this.#baseNamesMayContainBase(); }
  mayHaveBaseTag() {
    if (this.#mayHaveBase !== undefined) return this.#mayHaveBase;
    if (this.#baseNamesMayContainBase()) return (this.#mayHaveBase = true);
    return (this.#mayHaveBase = invalidBaseSummary(this.#columns,this.#nodeCount));
  }
  nodeLimit() { return this.#nodeCount; }
  parent(i) { return this.#columns.parent === null ? undefined : this.#columns.parent[i]; }
  nodeType(i) { return this.#columns.nodeType[i]; }
  ns(i) { const value = this.#columns.ns?.[i]; return bufferInteger(value) && value >= 0 && value < NS_SHORT.length ? NS_SHORT[value] : ''; }
  tagName(i) { return bufferTableValue(this.#columns.tagNames, this.#columns.tagId?.[i]); }
  firstChild(i) { return this.#columns.firstChild?.[i]; }
  nextSib(i) { return this.#columns.nextSib?.[i]; }
  text(i) { const t = this.#columns.textId?.[i]; if (!bufferInteger(t)) throw new TypeError('Invalid parser text index'); return t < 0 ? '' : bufferTableValue(this.#columns.strings, t); }
  publicId(i) { const t = this.#columns.pubId?.[i]; if (!bufferInteger(t)) throw new TypeError('Invalid parser public ID index'); return t < 0 ? '' : bufferTableValue(this.#columns.strings, t); }
  systemId(i) { const t = this.#columns.sysId?.[i]; if (!bufferInteger(t)) throw new TypeError('Invalid parser system ID index'); return t < 0 ? '' : bufferTableValue(this.#columns.strings, t); }
  attributeCount(i) { return bufferAttributeRange(this.#columns, i)?.count ?? 0; }
  // Read a single attr value / presence straight from the columns — no array,
  // no {name,value,prefix} objects. The hot read path (selectors hammer
  // getAttribute('class')/('id')) never materializes the attr list.
  attrGetPlain(i, name) {
    const range = bufferAttributeRange(this.#columns, i);
    if (range === null) return null;
    const {start, count} = range;
    const {attrNameId, attrNames, attrValueId, attrValues, attrPrefixId, attrPrefixes} = this.#columns;
    for (let k = 0; k < count; k++) {
      const at = start + k;
      if (bufferAttributeValue(attrNames, bufferAttributeIndex(attrNameId, at)) === name && !bufferAttributeValue(attrPrefixes, bufferAttributeIndex(attrPrefixId, at))) return bufferAttributeValue(attrValues, bufferAttributeIndex(attrValueId, at));
    }
    return null;
  }
  attrGet(i, name) {
    const range = bufferAttributeRange(this.#columns, i);
    if (range === null) return null;
    const {start, count} = range;
    const { attrNameId, attrNames, attrValueId, attrValues } = this.#columns;
    for (let k = 0; k < count; k++) if (bufferAttributeValue(attrNames, bufferAttributeIndex(attrNameId, start + k)) === name) return bufferAttributeValue(attrValues, bufferAttributeIndex(attrValueId, start + k));
    return null;
  }
  attrHas(i, name) {
    const range = bufferAttributeRange(this.#columns, i);
    if (range === null) return false;
    const {start, count} = range;
    const { attrNameId, attrNames } = this.#columns;
    for (let k = 0; k < count; k++) if (bufferAttributeValue(attrNames, bufferAttributeIndex(attrNameId, start + k)) === name) return true;
    return false;
  }
  attrs(i) {
    const range = bufferAttributeRange(this.#columns, i);
    if (range === null) return [];
    const {start, count} = range;
    const out = new bufferArrayCtor(count);
    bufferSetPrototype(out, null);
    const { attrNameId, attrNames, attrValueId, attrValues, attrPrefixId, attrPrefixes } = this.#columns;
    for (let k = 0; k < count; k++) {
      out[k] = {
        name: bufferAttributeValue(attrNames, bufferAttributeIndex(attrNameId, start + k)),
        value: bufferAttributeValue(attrValues, bufferAttributeIndex(attrValueId, start + k)),
        prefix: bufferAttributeValue(attrPrefixes, bufferAttributeIndex(attrPrefixId, start + k)) || '',
      };
    }
    bufferSetPrototype(out, bufferArrayPrototype);
    return out;
  }
}
