// Synchronous detached Event prototype check; no Window identity is observed.
export const EVENT_PATH_REMOVED = 'dom/eventPathRemoved.html';
export const CASES = Object.freeze([{path:EVENT_PATH_REMOVED,support:{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'},reason:'Synchronous Event prototype check with local testharness only.'}]);
