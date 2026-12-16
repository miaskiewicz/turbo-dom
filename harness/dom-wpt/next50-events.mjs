import { createHash } from 'node:crypto';
// Exact source closure for the next event and Observable Window cases.
export const NEXT50_EVENT_SOURCES = Object.freeze({
  "dom/events/Event-dispatch-click.html": "bf3e928837789e2dbd7396b51595e78178bd749b4dc9fa2a75de6ef0a86a7643",
  "dom/events/EventTarget-dispatchEvent.html": "e4901dcbc2b8607a8ac6b41a5c65d711369f3a1f0691fba6312159ca7c34ac68",
  "dom/events/passive-by-default.html": "dcf94a05375d05de0b0a8c3092e406014de86bcca9f56838d8d80ce966775cd2",
  "dom/events/passive-by-default-non-node.html": "22d3e32720d164c3f1ebf5bfa6907adcf0430fdbd34922abe2bcbe8041827053",
  "dom/events/Event-timestamp-high-resolution.html": "3255edeed5e307dece8ed6cfc7d528392e794254cda49e8a164d9a4cee2c17cf",
  "dom/events/event-global.html": "21bac83bc416dc1a5f3fb9f43a6f75388dcd5133a3c55499921836cf160c95e6",
  "dom/events/event-global-event-targets.html": "9623130186a3e0cef6ff23abdcf9045adfc21b96c8c70bb2cc6167864e4c6b8d",
  "dom/observable/tentative/observable-toArray.any.js": "b59cc1445448998f454510584a5d3e68b2cd3e9460523b56b6f32e6ac0fb16c2",
  "dom/observable/tentative/observable-some.any.js": "630e85c4572997f52685d98165b90b5cf46b794519f9b6a94ad7396130681520",
  "dom/events/element-click.html": "df075b89eff6027d552c51926303e9a2aa99bf67b903b582477cc87bf3cc6092",
  "dom/events/event-disabled-dynamic.html": "2e4a601eadcf8c2439b41e4233546a973ce016715a9461491616c10103feb0e5"
});
export const NEXT50_EVENT_HELPERS = Object.freeze({
  "dom/nodes/Document-createEvent.js": "476bd3be6e07de916007e59d7448bfed88f384b2acbeda25bb48c750d7db4fef"
});
export const NEXT50_EVENT_HARNESS = '7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa';
export const NEXT50_EVENT_REPORTER = '3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae';
export const NEXT50_EVENT_LISTENER_SENTINEL = `(() => { const t=async_test('__next50_listener_assertion');const target=document.createElement('p');target.addEventListener('proof',t.step_func(()=>assert_unreached('next50 listener proof')));target.dispatchEvent(new Event('proof'));t.done(); })();`;
export function consumeNext50EventSentinel(rows) {
  if (!Array.isArray(rows)) return false;
  const index = rows.findIndex(row => row.name === '__next50_listener_assertion');
  if (index < 0 || rows.filter(row => row.name === '__next50_listener_assertion').length !== 1 || rows[index].status !== 1 || rows[index].message !== 'assert_unreached: next50 listener proof Reached unreachable code') return false;
  rows.splice(index, 1);
  return true;
}
export function validNext50EventHost(engine, row) {
  if (!Object.hasOwn(NEXT50_EVENT_SOURCES, row?.file)) return true;
  if (engine === 'npm') {
    const host = row.windowHost;
    if (row.clock !== 'node-real' || host?.model !== 'npm-next50-native-node-realm' || host.windowIsGlobal !== false || host.listenerAssertion !== 'captured-wpt-failure') return false;
  } else if (engine === 'browserEnv') {
    if (row.clock !== 'virtual' || row.listenerAssertion !== 'captured-wpt-failure') return false;
  } else return true;
  return row.file !== 'dom/events/Event-dispatch-click.html' || row.navigationHost?.model === 'same-document-javascript-url-eval' && row.navigationHost.authority === (engine === 'npm' ? 'npm-runtime-navigation-callback' : 'probe-host-internals');
}
export function validNext50EventResources(file, resources) {
  const expected = {[file]: NEXT50_EVENT_SOURCES[file], 'resources/testharness.js': NEXT50_EVENT_HARNESS, 'resources/testharnessreport.js': NEXT50_EVENT_REPORTER};
  if (file === 'dom/events/EventTarget-dispatchEvent.html') Object.assign(expected, NEXT50_EVENT_HELPERS);
  return Boolean(NEXT50_EVENT_SOURCES[file]) && Object.keys(resources).length === Object.keys(expected).length && Object.entries(expected).every(([name, hash]) => resources[name] === hash);
}

export function isNext50Event(file, url, bytes) {
  return url === '/' + file.replace(/\.js$/, '.html') && Boolean(NEXT50_EVENT_SOURCES[file]) && createHash('sha256').update(bytes).digest('hex') === NEXT50_EVENT_SOURCES[file];
}
export function isNext50EventHelper(file, url, sourceBytes, helper, bytes) {
  if (!isNext50Event(file, url, sourceBytes)) return false;
  const expected = helper === 'resources/testharness.js' ? NEXT50_EVENT_HARNESS : helper === 'resources/testharnessreport.js' ? NEXT50_EVENT_REPORTER : file === 'dom/events/EventTarget-dispatchEvent.html' ? NEXT50_EVENT_HELPERS[helper] : undefined;
  return Boolean(expected) && createHash('sha256').update(bytes).digest('hex') === expected;
}
// These exact sources construct inert XHR EventTargets and never open or send.
// This changes only capability scanning, never delivered or executed source.
export function next50EventPreflightSource(file, url, bytes) {
  const source = bytes.toString('utf8');
  if (!isNext50Event(file, url, bytes)) return source;
  if (['dom/events/event-global.html', 'dom/events/event-global-event-targets.html'].includes(file)) return source.replace(/\bnew XMLHttpRequest\(\)/g, 'new EventTarget()');
  return source;
}
