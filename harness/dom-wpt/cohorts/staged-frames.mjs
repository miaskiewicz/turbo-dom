import { BLOBS } from '../frame-realm-document.mjs';
// Exact fixtures use staged blank frames in native and original frames in Chrome.
// This does not approve parser-created frame lifecycle or Window named properties.
export const CASES = Object.freeze(Object.keys(BLOBS).map(path => Object.freeze({
  path,
  support:Object.freeze({ npm:'unreviewed', browserEnv:'unreviewed', chrome:'unreviewed' }),
  reason:'Exact inert blank-frame fixture; native stages a real frame and reports replacement and any named-global shim.',
  variants:Object.freeze([Object.freeze({
    url:`/${path}`,
    support:Object.freeze({ npm:'unsupported', browserEnv:'reviewed', chrome:'reviewed' }),
    reason:'Native frame staging is source-specific; npm frame host is not reviewed.',
  })]),
})));
