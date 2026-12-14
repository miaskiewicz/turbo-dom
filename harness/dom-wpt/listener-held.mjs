// Exact fixtures with a confirmed listener-only false pass on a local host.
export const HELD_LISTENER_SOURCES=Object.freeze([
  'dom/events/Event-dispatch-detached-input-and-change.html',
  'dom/events/AddEventListenerOptions-signal.any.js',
]);
export const HELD_NPM_LISTENER_SOURCES=Object.freeze(['dom/events/EventTarget-this-of-listener.html']);
export const heldListener=(engine,file)=>(['npm','browserEnv'].includes(engine) && HELD_LISTENER_SOURCES.includes(file)) || (engine==='npm' && HELD_NPM_LISTENER_SOURCES.includes(file));
