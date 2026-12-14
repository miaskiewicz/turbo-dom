import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

test('live collections inherit ordinary Object methods like Chrome 158', () => {
  const { document } = createEnvironment('<html><body></body></html>');
  const element = document.createElement('div');
  element.innerHTML = '<i id="x"></i>';
  element.setAttribute('title', 'x');
  for (const list of [element.childNodes, element.children, element.attributes]) {
    assert.equal(typeof list.hasOwnProperty, 'function');
    assert.equal(list.hasOwnProperty('0'), true);
    assert.equal(list.hasOwnProperty('item'), false);
    assert.equal('hasOwnProperty' in list, true);
    assert.equal(typeof list.propertyIsEnumerable, 'function');
    assert.equal(typeof list.valueOf, 'function');
    assert.equal(typeof list.constructor, 'function');
    assert.equal(list.propertyIsEnumerable('0'), true);
  }
  assert.equal(element.children.namedItem('x'), element.firstChild);
  assert.equal(element.attributes.getNamedItem('title').value, 'x');
});
