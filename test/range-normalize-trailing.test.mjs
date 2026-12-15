import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

test('normalize updates ranges at empty text boundaries like Chrome 158', () => {
  const { document } = createEnvironment('');
  for (const [parts, at, expectedParent, offset] of [
    [['a', ''], 1, true, 1],
    [['a', 'b', ''], 2, true, 1],
    [['a', '', 'b', ''], 3, true, 1],
    [['a', '', 'b'], 1, false, 1],
  ]) {
    const div = document.createElement('div');
    div.append(...parts);
    const child = div.childNodes[at];
    const range = document.createRange();
    range.setStartBefore(child);
    range.setEnd(child, 0);
    div.normalize();
    assert.equal(range.collapsed, true);
    assert.equal(range.startContainer, expectedParent ? div : div.firstChild);
    assert.equal(range.startOffset, offset);
  }
});
