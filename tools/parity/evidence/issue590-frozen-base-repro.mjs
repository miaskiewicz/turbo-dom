// Separate remaining case; run with node from a checkout with the parser built.
import { createEnvironment } from '../../../src/runtime/index.mjs';
const { document, window } = createEnvironment(
  '<!doctype html><base href=assets/><a href=edit></a>',
  { url: 'https://example.com/shop/list' },
);
const anchor = document.querySelector('a'), base = document.querySelector('base');
const before = [document.baseURI, base.href, anchor.href];
window.history.replaceState(null, '', '/new/list');
console.log(JSON.stringify({ before, after: [document.baseURI, base.href, anchor.href] }, null, 2));
// Chrome after: [https://example.com/shop/assets/,
//                https://example.com/new/assets/,
//                https://example.com/shop/assets/edit]
// Current npm runtime resolves all three against /new/. This is a follow-up,
// not an accepted parity control or a reason to weaken the #590 regression.
