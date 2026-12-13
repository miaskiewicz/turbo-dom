import { REVIEWED_WORKERS } from '../dedicated-worker.mjs';

// Only the exact dedicated-worker URL is reviewed. Other worker types and
// Window variants keep their independent reviews and adapter requirements.
export const CASES = Object.freeze(Object.keys(REVIEWED_WORKERS).map(path => Object.freeze({
  path,
  support: Object.freeze({ npm: 'unreviewed', browserEnv: 'unreviewed', chrome: 'unreviewed' }),
  reason: 'Dedicated worker source and host are reviewed at the pinned blob; other variants are independent.',
  variants: Object.freeze([Object.freeze({
    url: `/${path.replace(/\.js$/, '.worker.html')}`,
    support: Object.freeze({ npm: 'unsupported', browserEnv: 'unsupported', chrome: 'reviewed' }),
    reason: 'Actual Chrome dedicated-worker host; npm and native worker hosts are not implemented.',
  })]),
})));
