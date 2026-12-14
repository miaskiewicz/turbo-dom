import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

test('live collection item converts its index like Chrome 158', () => {
  const { document } = createEnvironment('<html><body></body></html>');
  const element = document.createElement('div');
  element.innerHTML = '<i id="x"></i><b></b>';
  element.setAttribute('title', 'x');
  const name = node => node === null || node === undefined ? null : node.name ?? node.localName;
  for (const list of [element.childNodes, element.children, element.attributes]) {
    assert.equal(name(list.item(undefined)), name(list[0]));
    assert.equal(name(list.item('foo')), name(list[0]));
    assert.equal(name(list.item(1.9)), name(list[1]));
    assert.equal(list.item(-1), null);
    assert.equal(name(list.item(4294967296)), name(list[0]));
    assert.equal(name(list.item(NaN)), name(list[0]));
    assert.equal(name(list.item(Infinity)), name(list[0]));
    assert.throws(() => list.item(), TypeError);
    assert.throws(() => list.item(1n), TypeError);
    assert.throws(() => list.item(Symbol()), TypeError);
  }
  let calls = 0;
  const list = element.children;
  assert.equal(list.item({ valueOf() { calls++; element.firstChild.remove(); return 0; } }), element.firstChild);
  assert.equal(calls, 1);
});
