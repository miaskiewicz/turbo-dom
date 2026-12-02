import { test, expect } from 'vitest';

test('NodeFilter is installed by the shared environment surface', () => {
  expect(NodeFilter).toBe(window.NodeFilter);
  document.body.innerHTML = '<p>Hello <b>world</b></p>';
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  expect(walker.nextNode().data).toBe('Hello ');
  expect(walker.nextNode().data).toBe('world');
  expect(walker.nextNode()).toBe(null);
});
