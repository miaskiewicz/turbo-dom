// Resolved primitive snapshots only: no CSS policy or live backend references.
const fromUnits = String.fromCharCode;
const apply = Reflect.apply;
const NativeMap = Map,
  NativeSet = Set,
  NativeU16 = Uint16Array;
const min = Math.min;
const mapGet = Map.prototype.get,
  mapSet = Map.prototype.set,
  mapHas = Map.prototype.has;
const mapForEach = Map.prototype.forEach;
const mapSize = Object.getOwnPropertyDescriptor(Map.prototype, 'size').get;
const setHas = Set.prototype.has,
  setAdd = Set.prototype.add,
  setDelete = Set.prototype.delete;
const array = Array.isArray,
  valuesIterator = Array.prototype.values;
const define = Object.defineProperty;
const Failure = TypeError;
const NativeProxy = Proxy;
function append(array, value) {
  define(array, array.length, { __proto__: null, value, writable: true, enumerable: true, configurable: true });
}
function names(map) {
  const result = [];
  apply(mapForEach, map, [(value, key) => append(result, key)]);
  return result;
}
const entries = Object.entries;
const isInteger = Number.isInteger;
const kebab = (key) => key.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);

function decodeUnits(units) {
  if (!array(units) && !(units instanceof NativeU16)) {
    throw new TypeError('turbo-dom: invalid UTF16 computed style result');
  }
  let text = '';
  for (let start = 0; start < units.length; start += 8192) {
    const chunk = [];
    const end = min(start + 8192, units.length);
    for (let index = start; index < end; index++) {
      const unit = units[index];
      if (!isInteger(unit) || unit < 0 || unit > 65535) {
        throw new TypeError('turbo-dom: invalid UTF16 computed style result');
      }
      append(chunk, unit);
    }
    text += apply(fromUnits, undefined, chunk);
  }
  return text;
}
function copyValues(result) {
  const map = new NativeMap();
  const groups = [result.values, result.custom];
  for (let group = 0; group < groups.length; group++) {
    const pairs = entries(groups[group] ?? {});
    for (let index = 0; index < pairs.length; index++) apply(mapSet, map, [pairs[index][0], decodeUnits(pairs[index][1])]);
  }
  return map;
}
function propertyName(value) {
  const name = String(value);
  return name.startsWith('--') ? name : name.toLowerCase();
}
function pendingProperties(result, map) {
  const metadata = result.usedProperties;
  if (!array(metadata)) throw new Failure('turbo-dom: missing or invalid Rust usedProperties metadata');
  if (metadata.length === 0) return null;
  const pending = new NativeSet();
  for (let index = 0; index < metadata.length; index++) {
    const name = metadata[index];
    if (typeof name !== 'string' || name.length === 0 || !apply(mapHas, map, [name]))
      throw new Failure('turbo-dom: invalid Rust usedProperties metadata');
    apply(setAdd, pending, [name]);
  }
  return pending;
}
function presentation(result, map, callback, context) {
  if (callback === undefined) return (key) => apply(mapGet, map, [key]) ?? '';
  if (typeof callback !== 'function') throw new Failure('turbo-dom: resolveProperty must be a function');
  const pending = pendingProperties(result, map);
  if (pending === null) return (key) => apply(mapGet, map, [key]) ?? '';
  const presented = new NativeMap();
  return (key) => {
    if (apply(mapHas, presented, [key])) return apply(mapGet, presented, [key]);
    const base = apply(mapGet, map, [key]) ?? '';
    if (!apply(setHas, pending, [key])) return base;
    const value = callback(key, base, context);
    if (typeof value !== 'string') throw new Failure('turbo-dom: resolveProperty must return a string');
    apply(mapSet, presented, [key, value]);
    apply(setDelete, pending, [key]);
    return value;
  };
}
// --- Trusted-only fast path (npm default profile; see createComputedStyleProxy) ---
// The hardened path above owns each property's units via `append` (defineProperty per
// unit) so a poisoned Array.prototype index setter/species/iterator can never fire while
// an untrusted embedder (turbo-surf runs untrusted page scripts) materializes a snapshot.
// In a trusted host (a vitest test runner — not adversarial) that poison surface does not
// exist, so we own units with a plain pre-sized array (no defineProperty) and DEFER the
// per-property string build to first read. The snapshot is still eagerly owned + validated
// (mutation-immune, native-state disposal-safe), just not eagerly stringified — so an
// element whose test reads 3 of ~300 computed properties builds 3 strings, not 300.
function ownUnitsFast(units) {
  if (!array(units) && !(units instanceof NativeU16)) {
    throw new TypeError('turbo-dom: invalid UTF16 computed style result');
  }
  const owned = new Array(units.length);
  for (let index = 0; index < units.length; index++) {
    const unit = units[index];
    if (!isInteger(unit) || unit < 0 || unit > 65535) {
      throw new TypeError('turbo-dom: invalid UTF16 computed style result');
    }
    owned[index] = unit;
  }
  return owned;
}
function ownValuesFast(result) {
  const map = new NativeMap();
  const groups = [result.values, result.custom];
  for (let group = 0; group < groups.length; group++) {
    const pairs = entries(groups[group] ?? {});
    for (let index = 0; index < pairs.length; index++) apply(mapSet, map, [pairs[index][0], ownUnitsFast(pairs[index][1])]);
  }
  return map;
}
function stringFromUnits(units) {
  let text = '';
  for (let start = 0; start < units.length; start += 8192) {
    const end = min(start + 8192, units.length);
    const chunk = [];
    for (let index = start; index < end; index++) append(chunk, units[index]);
    text += apply(fromUnits, undefined, chunk);
  }
  return text;
}
function presentationLazy(result, map, callback, context) {
  const cache = new NativeMap();
  const base = (key) => {
    if (apply(mapHas, cache, [key])) return apply(mapGet, cache, [key]);
    const units = apply(mapGet, map, [key]);
    const text = units === undefined ? '' : stringFromUnits(units);
    apply(mapSet, cache, [key, text]);
    return text;
  };
  if (callback === undefined) return base;
  if (typeof callback !== 'function') throw new Failure('turbo-dom: resolveProperty must be a function');
  const pending = pendingProperties(result, map);
  if (pending === null) return base;
  const presented = new NativeMap();
  return (key) => {
    if (apply(mapHas, presented, [key])) return apply(mapGet, presented, [key]);
    const value0 = base(key);
    if (!apply(setHas, pending, [key])) return value0;
    const value = callback(key, value0, context);
    if (typeof value !== 'string') throw new Failure('turbo-dom: resolveProperty must return a string');
    apply(mapSet, presented, [key, value]);
    apply(setDelete, pending, [key]);
    return value;
  };
}
function honesty(lazy) {
  return lazy
    ? 'computed style is an owned Rust result with lazy stateless used-property presentation'
    : 'computed style is an owned serialized Rust result; no live layout or backend reads';
}
function memberValue(getValue, key) {
  return getValue(key.startsWith('--') ? key : kebab(key));
}
export function createComputedStyleProxy(result, version, options) {
  const callback = options?.resolveProperty;
  const context = callback === undefined ? undefined : options.propertyContext;
  // Trusted hosts (npm default profile) take the lazy fast path; untrusted embedders
  // (turbo-surf) keep the hardened eager path below byte-for-byte.
  const trusted = options?.trusted === true;
  const map = trusted ? ownValuesFast(result) : copyValues(result);
  const getValue = trusted
    ? presentationLazy(result, map, callback, context)
    : presentation(result, map, callback, context);
  return new NativeProxy(
    {},
    {
      get(_target, key) {
        if (key === '__v') return version;
        if (key === '__honest') return honesty(callback !== undefined);
        if (key === 'getPropertyValue') return (name) => getValue(propertyName(name));
        if (key === 'getPropertyPriority') return () => '';
        if (key === 'length') return apply(mapSize, map, []);
        if (key === 'item') return (index) => names(map)[index] ?? '';
        if (key === Symbol.iterator) {
          const keys = names(map);
          return () => apply(valuesIterator, keys, []);
        }
        if (typeof key !== 'string') return undefined;
        return memberValue(getValue, key);
      },
    },
  );
}
