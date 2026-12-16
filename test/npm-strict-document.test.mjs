import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { createEnvironment } from '../src/runtime/index.mjs';

const namespace = 'http://example.com/';
test('createDocument applies the owning mode to multi-colon names', () => {
  for (const [mode, local] of [['chrome-158', 'o'], ['spec', 'o:o']]) {
    const env = createEnvironment('<body>', { domConformance: mode });
    try {
      const impl = env.document.implementation;
      const root = impl.createDocument(namespace, 'f:o:o').documentElement;
      assert.equal(root.prefix, 'f');
      assert.equal(root.localName, local);
      assert.equal(root.namespaceURI, namespace);
      assert.throws(() => impl.createDocument(null, 'f::oo'), { name: mode === 'spec' ? 'NamespaceError' : 'InvalidCharacterError' });
      assert.throws(() => impl.createDocument(namespace, ':foo:bar'), { name: 'InvalidCharacterError' });
    } finally { env.reset(); }
  }
});
test('strict createDocument ignores a poisoned prefix setter', () => {
  const env = createEnvironment('<body>', { domConformance: 'spec' });
  try {
    let calls = 0;
    Object.defineProperty(env.window.Element.prototype, '__prefix', { configurable: true, set() { calls++; throw Error('guest'); } });
    const root = env.document.implementation.createDocument(namespace, 'f:o:o').documentElement;
    assert.equal(root.prefix, 'f');
    assert.equal(root.localName, 'o:o');
    assert.equal(calls, 0);
  } finally { delete env.window.Element.prototype.__prefix; env.reset(); }
});
