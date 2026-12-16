// Synchronous detached Event prototype check; no Window identity is observed.
export const EVENT_PATH_REMOVED = 'dom/eventPathRemoved.html';
export const WINDOW_EXTENDS_EVENT_TARGET = 'dom/window-extends-event-target.html';
export const CASES = Object.freeze([
  {path:EVENT_PATH_REMOVED,support:{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'},reason:'Synchronous Event prototype check with local testharness only.'},
  {path:WINDOW_EXTENDS_EVENT_TARGET,support:{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'},reason:'Synchronous Window EventTarget methods; npm owned Node-global host remains provisional.'},
]);
