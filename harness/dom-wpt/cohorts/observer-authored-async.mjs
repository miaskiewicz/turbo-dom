import { createHash } from 'node:crypto';
// Reviewed fixtures run the shared observer helper only after authored targets exist.
export const HISTORICAL_MUTATION = 'dom/historical-mutation-events.html';
export const TAKE_RECORDS = 'dom/nodes/MutationObserver-takeRecords.html';
export const OBSERVER_AUTHORED_BLOBS = Object.freeze({
  [HISTORICAL_MUTATION]:'4cfe12b5d7c145797869312f95b2aeed89a9a172740a35219d757c124056fb93',
  [TAKE_RECORDS]:'733978c79b301a107f371895345d6dffe4785976799b8fcb8fd0b374dc205f40',
  'dom/nodes/MutationObserver-characterData.html':'51cdccfd999e7c2f50b84a932488ed5f39004bc3c075092193c1f75fc1acce5c',
  'dom/nodes/MutationObserver-inner-outer.html':'93e16be599a75e718dfd1e70845e06d0c67f4e9b91aea10e676cf67b768b2ae2',
});
export const OBSERVER_HELPER = 'dom/nodes/mutationobservers.js';
export const OBSERVER_HELPER_SHA = 'b6ef8b6ca6262cbc2ad8562fdabbf91ec723f30e2b19cf95b159e038e8052e48';
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
export function isObserverAuthored(file, variant, bytes) {
  return variant === `/${file}` && Object.hasOwn(OBSERVER_AUTHORED_BLOBS,file) && sha(bytes) === OBSERVER_AUTHORED_BLOBS[file];
}
export function isObserverHelper(file, variant, bytes, helperPath, helperBytes) {
  return isObserverAuthored(file,variant,bytes) && helperPath === OBSERVER_HELPER && sha(helperBytes) === OBSERVER_HELPER_SHA;
}
export const CASES = Object.freeze(Object.keys(OBSERVER_AUTHORED_BLOBS).map(path => ({
  path, support:{npm:path===HISTORICAL_MUTATION?'unsupported':path===TAKE_RECORDS?'reviewed':'unreviewed',browserEnv:path===HISTORICAL_MUTATION?'unsupported':'reviewed',chrome:[HISTORICAL_MUTATION,TAKE_RECORDS].includes(path)?'reviewed':'unreviewed'},
  reason:path===TAKE_RECORDS ? 'Native drains virtual script tasks; npm drains Node microtasks and verifies a broken observer. Both remain provisional.' : path===HISTORICAL_MUTATION ? 'Local hosts are held until exact-type event delivery is proven; missing delivery can hide mutation events.' : 'Pinned observer fixture uses authored targets and callbacks at microtask checkpoints; native virtual-clock results remain provisional.',
})));
