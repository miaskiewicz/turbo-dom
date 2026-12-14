// Exact Observable WPT sources using promise tests, without frame/network or
// global-error observation. Native uses the bounded virtual-task adapter.
export const OBSERVABLE_ASYNC_CASES = Object.freeze([
  'dom/observable/tentative/observable-catch.any.js',
  'dom/observable/tentative/observable-every.any.js',
  'dom/observable/tentative/observable-find.any.js',
  'dom/observable/tentative/observable-first.any.js',
  'dom/observable/tentative/observable-last.any.js',
  'dom/observable/tentative/observable-reduce.any.js',
  'dom/observable/tentative/observable-take.any.js',
]);
export const CASES = Object.freeze(OBSERVABLE_ASYNC_CASES.map(path => Object.freeze({
  path,
  support:Object.freeze({npm:'unreviewed',browserEnv:'unreviewed',chrome:'unreviewed'}),
  reason:'Only the exact reviewed generated Window variant is covered.',
  variants:Object.freeze([Object.freeze({
    url:`/${path.replace(/\.js$/,'.html')}`,
    support:Object.freeze({npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'}),
    reason:'Bounded virtual timer hosts on npm and native; Chrome uses real timers.',
  })]),
})));
