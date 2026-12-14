// Synchronous state-preserving moves. These fixtures use authored markup or
// construct their own nodes; they do not depend on parser-time script effects,
// named window globals, asynchronous events, frames, or layout.
export const NODE_MOVE_BEFORE_CASES = Object.freeze([
  'dom/nodes/moveBefore/listed-form-element-reset.html',
  'dom/nodes/moveBefore/moveBefore-radio-groups.html',
  'dom/nodes/moveBefore/select-option-optgroup.html',
]);

// Chrome executes these original documents with native named window globals.
// The document probe does not yet model those names faithfully.
export const NODE_MOVE_BEFORE_CHROME_CASES = Object.freeze([
  'dom/nodes/moveBefore/live-range-updates.html',
  'dom/nodes/moveBefore/moveBefore-id-map.html',
  'dom/nodes/moveBefore/moveBefore-shadow-boundary-id-change.html',
]);

export const NAMED_GLOBAL_CASES = Object.freeze([
  'dom/nodes/moveBefore/moveBefore-dir.html',
  'dom/nodes/moveBefore/moveBefore-lang.html',
  'dom/nodes/moveBefore/nonce.html',
]);

export const CASES = Object.freeze([
  ...NAMED_GLOBAL_CASES.map(path => Object.freeze({path, support:Object.freeze({npm:path.endsWith('/nonce.html')?'unreviewed':'reviewed',browserEnv:'reviewed',chrome:'reviewed'}), reason:path.endsWith('/nonce.html')?'Fixture requires CSP response headers that npm does not model.':'Pinned synchronous fixture with staged named-ID bindings; native and npm results remain provisional.'})),
  ...NODE_MOVE_BEFORE_CASES.map(path => Object.freeze({
    path,
    support: Object.freeze({ npm:'unreviewed', browserEnv:'reviewed', chrome:'reviewed' }),
    reason:'Synchronous authored form and shadow-tree fixture; browser-env uses the document probe. Compare exact subtests with Chrome.',
  })),
  ...NODE_MOVE_BEFORE_CHROME_CASES.map(path => Object.freeze({
    path,
    support: Object.freeze({ npm:'unreviewed', browserEnv:'unreviewed', chrome:'reviewed' }),
    reason:'Synchronous original document requires named window globals; only Chrome has been reviewed.',
  })),
]);
