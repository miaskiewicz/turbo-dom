import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { clientHello, H2Frames, sanitizeHeaders } from './loopback.mjs';

const record = (payload) => Buffer.concat([Buffer.from([22, 3, 3, payload.length >> 8, payload.length & 255]), payload]);
const settings = Buffer.from([0, 0, 12, 4, 0, 0, 0, 0, 0, 0, 4, 0, 1, 0, 0, 0x0a, 0x0a, 0, 0, 0, 9]);
const preface = Buffer.from('PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n');

test('ClientHello accepts fragmented records and rejects truncated or wrong messages', () => {
  const message = Buffer.from([1, 0, 0, 3, 5, 6, 7]);
  const wire = Buffer.concat([record(message.subarray(0, 2)), record(message.subarray(2))]);
  assert.equal(clientHello(wire.subarray(0, wire.length - 1)), null);
  assert.deepEqual(clientHello(wire), message);
  assert.throws(() => clientHello(record(Buffer.from([2, 0, 0, 0]))));
  assert.throws(() => clientHello(Buffer.from([22, 3, 3, 255, 255])));
});

test('HTTP/2 preface and settings preserve order and unknown ids across chunks', () => {
  const wire = Buffer.concat([preface, settings]); const frames = new H2Frames();
  for (const byte of wire) frames.feed(Buffer.from([byte]));
  assert.equal(frames.complete(), true);
  assert.deepEqual(frames.frames[0].settings, [[4, 65536], [0x0a0a, 9]]);
  const bad = new H2Frames();
  assert.throws(() => bad.feed(Buffer.alloc(preface.length)));
  const malformed = new H2Frames();
  assert.throws(() => malformed.feed(Buffer.concat([preface, Buffer.from([0, 0, 1, 4, 0, 0, 0, 0, 0, 0])])));
  const partial = new H2Frames(); partial.feed(preface.subarray(0, 5)); assert.equal(partial.complete(), false);
});

test('headers preserve order but redact credentials and non-test paths', () => {
  assert.deepEqual(sanitizeHeaders([':method', 'GET', ':path', '/private?secret=1', 'authorization', 'secret', 'user-agent', 'test']), [[':method', 'GET'], [':path', '<redacted>'], ['authorization', '<redacted>'], ['user-agent', 'test']]);
  assert.throws(() => sanitizeHeaders(['x']));
  assert.deepEqual(sanitizeHeaders(['pragma', 'no-cache', 'cache-control', 'no-cache', 'pragma', 'token=secret', 'cache-control', 'private, token=secret']), [['pragma', 'no-cache'], ['cache-control', 'no-cache'], ['pragma', '<redacted>'], ['cache-control', '<redacted>']]);
});
