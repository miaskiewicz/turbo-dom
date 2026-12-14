// Exact WPT blobs audited for Chrome's real Window task and microtask queues.
import { createHash } from 'node:crypto';
import { gitBlobHash } from './generated-window.mjs';
export const CHROME_ASYNC_NODES = Object.freeze({
  'dom/nodes/MutationObserver-callback-order.window.js':'b223e46a004284d81efff9e7f14895ba57520573',
  'dom/nodes/MutationObserver-transient-registered-observers.window.js':'503392e94a3f5dd798a95c0636b176145e2f2cf8',
  'dom/nodes/moveBefore/mutation-observer-moved-subtree.window.js':'e00fd5bc7a42b9f0f9672e1ea76d90cc0df20a59',
});
export const CHROME_ASYNC_HELPERS = Object.freeze({
  '/resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa',
  '/resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae',
});
export function chromeAsyncNode(file, variant, source) {
  return variant === `/${file.replace(/\.js$/, '.html')}` && Object.hasOwn(CHROME_ASYNC_NODES,file) && gitBlobHash(source) === CHROME_ASYNC_NODES[file];
}
export function validChromeAsyncHelper(path, bytes) {
  return Object.hasOwn(CHROME_ASYNC_HELPERS,path) && createHash('sha256').update(bytes).digest('hex') === CHROME_ASYNC_HELPERS[path];
}
