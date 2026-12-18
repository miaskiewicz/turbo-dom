// rapidhash candidate for Chrome 158 PI reparse order.
// Copyright (C) 2024 Nicolas De Carli. BSD-2-Clause; see pi-order.LICENSE.
const mask = (1n << 64n) - 1n;
const secret = [0x2d358dccaa6c78a5n, 0x8bb84b93962eacc9n, 0x4b33a62ed433d4a3n];
const seed = 0xbdd89aa982704029n;
const apply = Reflect.apply, charCodeAt = String.prototype.charCodeAt;
const toBig = BigInt, toNumber = Number, define = Object.defineProperty, create = Object.create;
const nameHashes = new Map(), mapGet = Map.prototype.get, mapSet = Map.prototype.set;
let nameHashCount = 0;
const code = (name, i) => apply(charCodeAt, name, [i]);
const mix = (a, b) => { const p = a * b; return (p & mask) ^ ((p >> 64n) & mask); };
function nameBytes(name) {
  let latin = true;
  for (let i = 0; i < name.length; i++) if (code(name, i) > 255) { latin = false; break; }
  const n = name.length * (latin ? 1 : 2);
  const byte = i => { const value = code(name, latin ? i : (i >> 1)); return latin || !(i & 1) ? value & 255 : value >> 8; };
  const read = (offset, length) => {
    let value = 0n;
    for (let i = 0; i < length; i++) value |= toBig(byte(offset + i)) << toBig(i * 8);
    return value;
  };
  return {n,byte,read};
}
function shortHashWords(n,byte,read) {
  let a=0n,b=0n;
  if (n >= 4) {
    const delta = n >= 8 ? 4 : 0;
    a = (read(0, 4) << 32n) | read(n - 4, 4);
    b = (read(delta, 4) << 32n) | read(n - 4 - delta, 4);
  } else if (n) a = (toBig(byte(0)) << 56n) | (toBig(byte(n >> 1)) << 32n) | toBig(byte(n - 1));

  return {a,b};
}
function hashName(name) {
  const {n,byte,read}=nameBytes(name);
  let state = seed ^ mix(seed ^ secret[0], secret[1]) ^ toBig(n), a = 0n, b = 0n;
  if (n <= 16) {
    ({a,b}=shortHashWords(n,byte,read));
  } else {
    let offset = 0, remain = n;
    if (remain > 48) {
      let v = state, w = state;
      do {
        state = mix(read(offset, 8) ^ secret[0], read(offset + 8, 8) ^ state);
        v = mix(read(offset + 16, 8) ^ secret[1], read(offset + 24, 8) ^ v);
        w = mix(read(offset + 32, 8) ^ secret[2], read(offset + 40, 8) ^ w);
        offset += 48; remain -= 48;
      } while (remain >= 48);
      state ^= v ^ w;
    }
    if (remain > 16) {
      state = mix(read(offset, 8) ^ secret[2], read(offset + 8, 8) ^ state ^ secret[1]);
      if (remain > 32) state = mix(read(offset + 16, 8) ^ secret[2], read(offset + 24, 8) ^ state);
    }
    a = read(offset + remain - 16, 8); b = read(offset + remain - 8, 8);
  }
  const product = (a ^ secret[1]) * (b ^ state);
  const hash = mix((product & mask) ^ secret[0] ^ toBig(n), ((product >> 64n) & mask) ^ secret[1]) & 0xffffffn;
  return toNumber(hash || 0x800000n);
}
function cachedHash(name) {
  if (name.length > 64) return hashName(name);
  const cached = apply(mapGet, nameHashes, [name]);
  if (cached !== undefined) return cached;
  const result = hashName(name);
  if (nameHashCount < 256) { apply(mapSet, nameHashes, [name, result]); nameHashCount++; }
  return result;
}
function append(array, value) { define(array, array.length, { value, writable: true, enumerable: true, configurable: true }); }
function table(size) { const result = create(null); result.length = size; return result; }

function orderedAttributes(attrs,buckets) {
  const ordered = [];
  for (let i = 0; i < buckets.length; i++) if (buckets[i] !== undefined) append(ordered, attrs[buckets[i]]);
  return ordered;
}
// A bounded fallback avoids pathological collision work; see the PI evidence.
export function orderPiAttributes(attrs) {
  if (attrs.length < 2) return attrs;
  let work = 0, buckets = table(8), count = 0;
  const insert = (target, index) => {
    let i = cachedHash(attrs[index][0]) & (target.length - 1), probe = 1;
    for (;;) {
      if (++work > 1_000_000) return false;
      if (target[i] === undefined) break;
      i = (i + probe++) & (target.length - 1);
    }
    target[i] = index;
    return true;
  };
  for (let index = 0; index < attrs.length; index++) {
    if (!insert(buckets, index)) return attrs;
    if (++count * 2 >= buckets.length) {
      const previous = buckets; buckets = table(previous.length * 2);
      for (let j = 0; j < previous.length; j++) if (previous[j] !== undefined && !insert(buckets, previous[j])) return attrs;
    }
  }
  return orderedAttributes(attrs,buckets);
}
