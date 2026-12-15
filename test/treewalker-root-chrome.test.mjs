import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createEnvironment} from '../src/runtime/index.mjs';

test('TreeWalker sibling steps stay within the root', () => {
  const expected = JSON.parse(readFileSync(new URL('../docs/evidence/dom-conformance-v0.8.11/npm-treewalker-root/treewalker-root-chrome.json', import.meta.url))).rows;
  const {document} = createEnvironment(), box = document.createElement('div');
  box.innerHTML = '<i>a</i><b>b</b><em>c</em>';
  document.body.appendChild(box);
  const roots = [box.children[1], box.children[1].firstChild, document.implementation.createHTMLDocument('').doctype];
  const rows = roots.map(root => {
    let calls = 0;
    const walker = document.createTreeWalker(root, 0xffffffff, () => { calls++; return 1; });
    Object.defineProperty(root, 'nextSibling', {get() { throw Error('next getter'); }});
    Object.defineProperty(root, 'previousSibling', {get() { throw Error('previous getter'); }});
    const next = walker.nextSibling(), prev = walker.previousSibling();
    return {next: next === null, prev: prev === null, same: walker.currentNode === root, calls};
  });
  assert.deepEqual(rows, expected);
});
