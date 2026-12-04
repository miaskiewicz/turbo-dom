// G2 compact binary wire decoder for the CSS resolve response. The opt-in
// `wire-bin-v1` result protocol swaps the JSON string transport (JSON.stringify
// in Rust + JSON.parse here) for this length-prefixed byte format, which avoids
// serializing each UTF-16 property value as a JSON array of numbers. The encoder
// is Rust `css_resolve::result_bin`; this decoder reproduces the exact object
// shape JSON.parse would have produced (plain arrays of u16 numbers for values).
//
// Layout (little-endian): u8 geometryOnly, u32 rowCount, then per row:
//   u32 id, f64 fontSizePx, f64 rootFontSizePx, decoration,
//   map values, map rendererValues, map custom, u32 keyCount, keyCount * str.
// map = u32 entryCount + entryCount * (str key, units value).
// str = u32 byteLen + utf8 bytes. units = u32 count + count * u16.
// decoration = u8 present; if 1: units value, str origin, u8 important,
//   u8 inline, u32 order0, u32 order1.

// The binary transport only runs in a real host (never the bare-V8 parser load),
// so the UTF-8 decoder is created lazily on first use rather than at module eval.
let utf8;
function decodeUtf8(bytes, start, end) {
  utf8 ??= new TextDecoder();
  return utf8.decode(bytes.subarray(start, end));
}

// Shared cursor over one response buffer. A fresh reader per decode keeps the
// decode re-entrant (the bulk memo decodes once per version on its own buffer).
function reader(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let pos = 0;
  const u8 = () => bytes[pos++];
  const u32 = () => {
    const value = view.getUint32(pos, true);
    pos += 4;
    return value;
  };
  const f64 = () => {
    const value = view.getFloat64(pos, true);
    pos += 8;
    return value;
  };
  const str = () => {
    const length = u32();
    const value = decodeUtf8(bytes, pos, pos + length);
    pos += length;
    return value;
  };
  const units = () => {
    const count = u32();
    const out = new Array(count);
    for (let index = 0; index < count; index++) {
      out[index] = view.getUint16(pos, true);
      pos += 2;
    }
    return out;
  };
  return { u8, u32, f64, str, units };
}

function map(read) {
  const count = read.u32();
  const out = {};
  for (let index = 0; index < count; index++) out[read.str()] = read.units();
  return out;
}

function decoration(read) {
  if (read.u8() === 0) return null;
  const value = read.units();
  const origin = read.str();
  const important = read.u8() !== 0;
  const inline = read.u8() !== 0;
  const order = [read.u32(), read.u32()];
  return { value, origin, important, inline, order };
}

function keys(read) {
  const count = read.u32();
  const out = new Array(count);
  for (let index = 0; index < count; index++) out[index] = read.str();
  return out;
}

function row(read) {
  const id = read.u32();
  const fontSizePx = read.f64();
  const rootFontSizePx = read.f64();
  const declaredTextDecoration = decoration(read);
  const values = map(read);
  const rendererValues = map(read);
  const custom = map(read);
  const publicKeys = keys(read);
  return { id, values, rendererValues, custom, publicKeys, fontSizePx, rootFontSizePx, declaredTextDecoration };
}

export function decodeBinaryResponse(bytes) {
  const read = reader(bytes);
  const geometryOnly = read.u8() !== 0;
  const count = read.u32();
  const targets = new Array(count);
  for (let index = 0; index < count; index++) targets[index] = row(read);
  return { abiVersion: 1, geometryOnly, targets };
}
