import { HELD_LISTENER_SOURCES } from '../listener-held.mjs';
// Reviewed synchronous Observable sources at the pinned WPT revision. They
// create no async tests, workers, timers, parser-time dependencies or global
// error observers. Each Window variant is reviewed independently of workers.
export const OBSERVABLE_WINDOW_CASES = Object.freeze([
  'dom/observable/tentative/observable-drop.any.js',
  'dom/observable/tentative/observable-event-target.any.js',
  'dom/observable/tentative/observable-event-target.window.js',
  'dom/observable/tentative/observable-filter.any.js',
  'dom/observable/tentative/observable-flatMap.any.js',
  'dom/observable/tentative/observable-map.any.js',
  'dom/observable/tentative/observable-switchMap.any.js',
]);
export const CASES = Object.freeze(OBSERVABLE_WINDOW_CASES.map(path => Object.freeze({
  path,
  support: Object.freeze(HELD_LISTENER_SOURCES.includes(path) ? {npm:'unsupported',browserEnv:'unsupported',chrome:'reviewed'} : { npm:'unreviewed', browserEnv:'unreviewed', chrome:'unreviewed' }),
  reason: 'Only the synchronous generated Window variant was reviewed.',
  variants: Object.freeze([Object.freeze({
    url: `/${path.replace(/\.js$/, '.html')}`,
    support: Object.freeze(HELD_LISTENER_SOURCES.includes(path) ? {npm:'unsupported',browserEnv:'unsupported',chrome:'reviewed'} : { npm:'reviewed', browserEnv:'reviewed', chrome:'reviewed' }),
    reason: HELD_LISTENER_SOURCES.includes(path) ? 'Subscriber delivery is not verified on local hosts.' : 'Synchronous Observable test in an ordinary Window; worker variants remain unreviewed.',
  })]),
})));
