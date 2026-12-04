import test from 'node:test';
import assert from 'node:assert/strict';
import { decodeBinaryResponse } from '../src/runtime/css-binary-codec.mjs';

// A JS mirror of the Rust `css_resolve::result_bin` encoder, used only to drive
// the decoder through every branch deterministically (the live round-trip against
// the real backend is covered by css-result-protocol.test.mjs).
function u32(out, value) {
	out.push(value & 0xff, (value >>> 8) & 0xff, (value >>> 16) & 0xff, (value >>> 24) & 0xff);
}
function f64(out, value) {
	const view = new DataView(new ArrayBuffer(8));
	view.setFloat64(0, value, true);
	for (let i = 0; i < 8; i++) out.push(view.getUint8(i));
}
function str(out, value) {
	const bytes = new TextEncoder().encode(value);
	u32(out, bytes.length);
	for (const byte of bytes) out.push(byte);
}
function units(out, codes) {
	u32(out, codes.length);
	for (const code of codes) out.push(code & 0xff, (code >>> 8) & 0xff);
}
function map(out, entries) {
	u32(out, entries.length);
	for (const [key, value] of entries) {
		str(out, key);
		units(out, value);
	}
}
function row(out, data) {
	u32(out, data.id);
	f64(out, data.fontSizePx);
	f64(out, data.rootFontSizePx);
	if (data.decoration === null) out.push(0);
	else {
		out.push(1);
		units(out, data.decoration.value);
		str(out, data.decoration.origin);
		out.push(data.decoration.important ? 1 : 0);
		out.push(data.decoration.inline ? 1 : 0);
		u32(out, data.decoration.order[0]);
		u32(out, data.decoration.order[1]);
	}
	map(out, data.values);
	map(out, data.rendererValues);
	map(out, data.custom);
	u32(out, data.publicKeys.length);
	for (const key of data.publicKeys) str(out, key);
}
function encode(geometryOnly, rows) {
	const out = [];
	out.push(geometryOnly ? 1 : 0);
	u32(out, rows.length);
	for (const data of rows) row(out, data);
	return new Uint8Array(out);
}

test('binary codec round-trips the resolve response shape', () => {
	const rows = [
		{
			id: 7,
			fontSizePx: 14.5,
			rootFontSizePx: 16,
			decoration: { value: [117, 110], origin: 'author', important: true, inline: false, order: [2, 3] },
			values: [['color', [114, 103, 98]]],
			rendererValues: [['color', [114, 103, 98]], ['--x', [49]]],
			custom: [['--x', [49]]],
			publicKeys: ['color', '--x'],
		},
		{
			id: 9,
			fontSizePx: 0,
			rootFontSizePx: 16,
			decoration: null,
			values: [],
			rendererValues: [],
			custom: [],
			publicKeys: [],
		},
	];
	const decoded = decodeBinaryResponse(encode(false, rows));
	assert.equal(decoded.abiVersion, 1);
	assert.equal(decoded.geometryOnly, false);
	assert.equal(decoded.targets.length, 2);
	const first = decoded.targets[0];
	assert.equal(first.id, 7);
	assert.equal(first.fontSizePx, 14.5);
	assert.equal(first.rootFontSizePx, 16);
	assert.deepEqual(first.values, { color: [114, 103, 98] });
	assert.deepEqual(first.rendererValues, { color: [114, 103, 98], '--x': [49] });
	assert.deepEqual(first.custom, { '--x': [49] });
	assert.deepEqual(first.publicKeys, ['color', '--x']);
	assert.deepEqual(first.declaredTextDecoration, { value: [117, 110], origin: 'author', important: true, inline: false, order: [2, 3] });
	const second = decoded.targets[1];
	assert.equal(second.declaredTextDecoration, null);
	assert.deepEqual(second.values, {});
	assert.deepEqual(second.publicKeys, []);
});

test('binary codec carries the geometry-only flag', () => {
	const decoded = decodeBinaryResponse(encode(true, []));
	assert.equal(decoded.geometryOnly, true);
	assert.equal(decoded.targets.length, 0);
});
