// Exact fixtures with a confirmed listener-only false pass on a local host.
export const HELD_LISTENER_SOURCES=Object.freeze([
  'dom/observable/tentative/observable-event-target.window.js',
]);
export const HELD_NPM_LISTENER_SOURCES=Object.freeze([]);
export const heldListener=(engine,file)=>(['npm','browserEnv'].includes(engine) && HELD_LISTENER_SOURCES.includes(file)) || (engine==='npm' && HELD_NPM_LISTENER_SOURCES.includes(file));
