import { SOURCE, VARIANTS } from '../range-shadow-query.mjs';
export const CASES = Object.freeze([Object.freeze({
  path:SOURCE,
  support:Object.freeze({npm:'unreviewed',browserEnv:'unreviewed',chrome:'unreviewed'}),
  reason:'Only the exact URL-bearing variants are reviewed.',
  variants:Object.freeze(VARIANTS.map(url => Object.freeze({url,
    support:Object.freeze({npm:'reviewed',browserEnv:'unreviewed',chrome:'reviewed'}),
    reason:'Synchronous load handler with exact shadow-mode URL.',
  }))),
})]);
