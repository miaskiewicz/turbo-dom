import { HELD_LISTENER_SOURCES } from '../listener-held.mjs';
// Exact WPT blobs whose async_test callbacks finish synchronously during event
// dispatch. These require no task queue, navigation, layout or external host.
export const DOMCONTENT_SOURCE = 'dom/events/Event-dispatch-order.html';
export const EVENT_SYNC_BLOBS = Object.freeze({
  [DOMCONTENT_SOURCE]: 'ca94434595c6ee19fb0f6982f56da0d005b4586c',
  'dom/events/Event-initEvent.html': 'ad1018d4daf7ba665a658119e2e6954a1a7edce2',
  'dom/events/Event-init-while-dispatching.html': '2aa1f6701c4c4bae28c6308d95bd4c6edbf13026',
  'dom/events/Event-type-empty.html': '225b85a613a6557c581a5989c7ed54c5641576ab',
  'dom/events/Event-dispatch-detached-click.html': '76ea3d78ba74e027c7a9148257f437b52b73250a',
  'dom/events/non-cancelable-when-passive/generic-events-stay-cancelable.html': '961794728d3799a2096bad18dd60e79f619533a4',
  'dom/events/Event-stopImmediatePropagation.html': 'b75732257a89dd1174d9904239e7899ce7b85fab',
});
export const CASES = Object.freeze(Object.keys(EVENT_SYNC_BLOBS).map(path => Object.freeze({
  path,
  support: Object.freeze({ npm:'unreviewed', browserEnv:'unreviewed', chrome:'unreviewed' }),
  reason: 'Exact synchronous event fixture and its authored markup were reviewed.',
  variants: Object.freeze([Object.freeze({
    url: `/${path}`,
    support: Object.freeze(HELD_LISTENER_SOURCES.includes(path) ? {npm:'unsupported',browserEnv:'unsupported',chrome:'reviewed'} : {npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'}),
    reason: HELD_LISTENER_SOURCES.includes(path) ? 'Both local hosts are held until listener delivery is verified.' : path === DOMCONTENT_SOURCE ? 'Native and npm dispatch synthetic DOMContentLoaded; results remain provisional.' : path.endsWith('Event-stopImmediatePropagation.html') ? 'npm forwards uncaught single-test errors through a synthetic event; results remain provisional.' : path.endsWith('Event-initEvent.html') || path.endsWith('Event-init-while-dispatching.html') ? 'Listener assertion sentinel is required; results remain provisional.' : 'Pinned source uses synchronous dispatch; npm excludes cases with exception-realm uncertainty.',
  })]),
})));
