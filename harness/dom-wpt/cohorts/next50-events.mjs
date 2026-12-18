import { NEXT50_EVENT_SOURCES } from '../next50-events.mjs';
// Review is limited to one exact ordinary Window URL per source.
export const CASES = Object.freeze(Object.keys(NEXT50_EVENT_SOURCES).map(path => ({
  path,
  support:{npm:'unreviewed', browserEnv:'unreviewed', chrome:'unreviewed'},
  reason:'Pinned event, listener, clock and Observable source review; exact Window adapter only.',
  variants:[{
    url:'/' + path.replace(/\.js$/, '.html'),
    support:{npm:'reviewed', browserEnv:'reviewed', chrome:'reviewed'},
    reason:'Authored source and helpers run unchanged with canonical assertion proofs and bounded task delivery.',
  }],
})));
