import { strict as assert } from 'node:assert';
import { createHash } from 'node:crypto';
import { test } from 'node:test';
import { verifyPin, verifyRuntime } from './chrome-adapter.mjs';

test('binary, Stable platform, version and CDP runtime must match the exact pin', () => {
  const binary = Buffer.from('fake test binary');
  const pin = { channel: 'Stable', platform: 'mac-arm64', version: '158.0.8127.88', v8_version: '15.8.62.31', executable_sha256: createHash('sha256').update(binary).digest('hex') };
  verifyPin(pin, binary, `Google Chrome for Testing ${pin.version}`);
  verifyRuntime(pin, { product: `Chrome/${pin.version}`, jsVersion: pin.v8_version });
  assert.throws(() => verifyPin({ ...pin, channel: 'Beta' }, binary, `Google Chrome for Testing ${pin.version}`));
  assert.throws(() => verifyPin(pin, Buffer.from('different'), `Google Chrome for Testing ${pin.version}`));
  assert.throws(() => verifyPin(pin, binary, 'Google Chrome for Testing 159.0.0.0'));
  assert.throws(() => verifyRuntime(pin, { product: `Chrome/${pin.version}`, jsVersion: '15.7' }));
});
