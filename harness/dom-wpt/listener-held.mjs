// Exact fixtures with a confirmed listener-only false pass on a local host.
export const HELD_LISTENER_SOURCES=Object.freeze([
  'dom/events/AddEventListenerOptions-signal.any.js',
  'dom/events/Event-cancelBubble.html',
  'dom/events/Event-dispatch-bubble-canceled.html',
  'dom/events/Event-dispatch-propagation-stopped.html',
  'dom/events/EventListenerOptions-capture.html',
  'dom/events/Event-init-while-dispatching.html',
  'dom/events/EventTarget-constructible.any.js',
  'dom/events/legacy-pre-activation-behavior.window.js',
]);
export const HELD_NPM_LISTENER_SOURCES=Object.freeze(['dom/events/EventTarget-this-of-listener.html']);
export const heldListener=(engine,file)=>(['npm','browserEnv'].includes(engine) && HELD_LISTENER_SOURCES.includes(file)) || (engine==='npm' && HELD_NPM_LISTENER_SOURCES.includes(file));
