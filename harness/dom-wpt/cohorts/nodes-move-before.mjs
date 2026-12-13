// Synchronous state-preserving moves. These fixtures use authored markup or
// construct their own nodes; they do not depend on parser-time script effects,
// named window globals, asynchronous events, frames, or layout.
export const NODE_MOVE_BEFORE_CASES = Object.freeze([
  'dom/nodes/moveBefore/listed-form-element-reset.html',
  'dom/nodes/moveBefore/moveBefore-radio-groups.html',
  'dom/nodes/moveBefore/select-option-optgroup.html',
]);
export const CASES = Object.freeze(NODE_MOVE_BEFORE_CASES.map(path => Object.freeze({
  path,
  support: Object.freeze({ npm:'unreviewed', browserEnv:'reviewed', chrome:'reviewed' }),
  reason:'Synchronous authored form and shadow-tree fixture; browser-env uses the document probe. Compare exact subtests with Chrome.',
})));
