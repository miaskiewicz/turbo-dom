// Authored HTML precedes each synchronous test. The tests use static class
// markup and live collections, without frames, timers or parser-time effects.
export const CLASS_DOCUMENT_CASES = Object.freeze([
  '01', '02', '03', '04', '05', '06', '07', '08', '09',
  '12', '13', '14', '15', '16', '17', '18',
  '19', '20', '21', '22', '23', '24', '25', '26', '27', '28', '29',
].map(n => `dom/nodes/getElementsByClassName-${n}.htm`));
export const CASES = Object.freeze(CLASS_DOCUMENT_CASES.map(path => Object.freeze({
  path,
  support: Object.freeze({ npm:'unreviewed', browserEnv:'reviewed', chrome:'reviewed' }),
  reason:'Synchronous class collection test with authored markup before the test script; no frame or task host required.',
})));
