import { HELD_LISTENER_SOURCES, HELD_NPM_LISTENER_SOURCES } from '../listener-held.mjs';
import { EVENT_WINDOW_BLOBS } from './npm-window-events.mjs';
// Pinned WPT DOM events and abort source inventory. Generated from git ls-tree
// at e4262470e942d456c363f674c6b5eec749845aca, then individually reviewed
// where indicated. This is a source inventory, not the WPT generated manifest.
const PATHS = Object.freeze([
  "dom/abort/AbortSignal.any.js",
  "dom/abort/abort-signal-any-crash.html",
  "dom/abort/abort-signal-any.any.js",
  "dom/abort/abort-signal-timeout.html",
  "dom/abort/crashtests/any-on-abort.html",
  "dom/abort/crashtests/timeout-close.html",
  "dom/abort/event.any.js",
  "dom/abort/reason-constructor.html",
  "dom/abort/timeout.any.js",
  "dom/events/AddEventListenerOptions-once.any.js",
  "dom/events/AddEventListenerOptions-passive.any.js",
  "dom/events/AddEventListenerOptions-signal.any.js",
  "dom/events/Body-FrameSet-Event-Handlers.html",
  "dom/events/CustomEvent.html",
  "dom/events/Event-cancelBubble.html",
  "dom/events/Event-constants.html",
  "dom/events/Event-constructors.any.js",
  "dom/events/Event-defaultPrevented-after-dispatch.html",
  "dom/events/Event-defaultPrevented.html",
  "dom/events/Event-dispatch-bubble-canceled.html",
  "dom/events/Event-dispatch-bubbles-false.html",
  "dom/events/Event-dispatch-bubbles-true.html",
  "dom/events/Event-dispatch-click.html",
  "dom/events/Event-dispatch-click.tentative.html",
  "dom/events/Event-dispatch-detached-click.html",
  "dom/events/Event-dispatch-detached-input-and-change.html",
  "dom/events/Event-dispatch-handlers-changed.html",
  "dom/events/Event-dispatch-listener-order.window.js",
  "dom/events/Event-dispatch-multiple-cancelBubble.html",
  "dom/events/Event-dispatch-multiple-stopPropagation.html",
  "dom/events/Event-dispatch-omitted-capture.html",
  "dom/events/Event-dispatch-on-disabled-elements.html",
  "dom/events/Event-dispatch-order-at-target.html",
  "dom/events/Event-dispatch-order.html",
  "dom/events/Event-dispatch-other-document.html",
  "dom/events/Event-dispatch-propagation-stopped.html",
  "dom/events/Event-dispatch-redispatch.html",
  "dom/events/Event-dispatch-reenter.html",
  "dom/events/Event-dispatch-single-activation-behavior.html",
  "dom/events/Event-dispatch-target-moved.html",
  "dom/events/Event-dispatch-target-removed.html",
  "dom/events/Event-dispatch-throwing-multiple-globals.html",
  "dom/events/Event-dispatch-throwing.html",
  "dom/events/Event-init-while-dispatching.html",
  "dom/events/Event-initEvent.html",
  "dom/events/Event-isTrusted.any.js",
  "dom/events/Event-propagation.html",
  "dom/events/Event-returnValue.html",
  "dom/events/Event-stopImmediatePropagation.html",
  "dom/events/Event-stopPropagation-cancel-bubbling.html",
  "dom/events/Event-subclasses-constructors.html",
  "dom/events/Event-timestamp-cross-realm-getter.html",
  "dom/events/Event-timestamp-high-resolution.html",
  "dom/events/Event-timestamp-high-resolution.https.html",
  "dom/events/Event-timestamp-safe-resolution.html",
  "dom/events/Event-type-empty.html",
  "dom/events/Event-type.html",
  "dom/events/EventListener-addEventListener.sub.window.js",
  "dom/events/EventListener-handleEvent-cross-realm.html",
  "dom/events/EventListener-handleEvent-not-callable-after-caught-exception.html",
  "dom/events/EventListener-handleEvent.html",
  "dom/events/EventListener-incumbent-global-1.sub.html",
  "dom/events/EventListener-incumbent-global-2.sub.html",
  "dom/events/EventListener-incumbent-global-subframe-1.sub.html",
  "dom/events/EventListener-incumbent-global-subframe-2.sub.html",
  "dom/events/EventListener-incumbent-global-subsubframe.sub.html",
  "dom/events/EventListener-invoke-legacy.html",
  "dom/events/EventListenerOptions-capture.html",
  "dom/events/EventTarget-add-listener-platform-object.html",
  "dom/events/EventTarget-add-remove-listener.any.js",
  "dom/events/EventTarget-addEventListener.any.js",
  "dom/events/EventTarget-constructible.any.js",
  "dom/events/EventTarget-dispatchEvent-returnvalue.html",
  "dom/events/EventTarget-dispatchEvent.html",
  "dom/events/EventTarget-removeEventListener.any.js",
  "dom/events/EventTarget-this-of-listener.html",
  "dom/events/EventTarget-window-constructor.html",
  "dom/events/KeyEvent-initKeyEvent.html",
  "dom/events/click-on-absolute-pseudo.html",
  "dom/events/element-click.html",
  "dom/events/event-disabled-dynamic.html",
  "dom/events/event-global-event-targets.html",
  "dom/events/event-global-extra.window.js",
  "dom/events/event-global-is-still-set-when-coercing-beforeunload-result.html",
  "dom/events/event-global-is-still-set-when-reporting-exception-onerror.html",
  "dom/events/event-global-replaceable.html",
  "dom/events/event-global-set-before-handleEvent-lookup.window.js",
  "dom/events/event-global.html",
  "dom/events/event-global.worker.js",
  "dom/events/event-handler-attribute-replace-preserves-passive.html",
  "dom/events/event-listener-not-fully-active-adopted-node.html",
  "dom/events/event-listener-not-fully-active-callback.html",
  "dom/events/event-listener-not-fully-active-navigated.html",
  "dom/events/event-listener-not-fully-active-target.html",
  "dom/events/event-src-element-nullable.html",
  "dom/events/focus-event-document-move.html",
  "dom/events/handler-count.html",
  "dom/events/keypress-dispatch-crash.html",
  "dom/events/label-default-action.html",
  "dom/events/legacy-pre-activation-behavior.window.js",
  "dom/events/mouse-event-retarget.html",
  "dom/events/no-focus-events-at-clicking-editable-content-in-link.html",
  "dom/events/non-cancelable-when-passive/generic-events-stay-cancelable.html",
  "dom/events/non-cancelable-when-passive/non-passive-mousewheel-event-listener-on-body.html",
  "dom/events/non-cancelable-when-passive/non-passive-mousewheel-event-listener-on-div.html",
  "dom/events/non-cancelable-when-passive/non-passive-mousewheel-event-listener-on-document.html",
  "dom/events/non-cancelable-when-passive/non-passive-mousewheel-event-listener-on-root.html",
  "dom/events/non-cancelable-when-passive/non-passive-mousewheel-event-listener-on-window.html",
  "dom/events/non-cancelable-when-passive/non-passive-touchmove-event-listener-on-body.html",
  "dom/events/non-cancelable-when-passive/non-passive-touchmove-event-listener-on-div.html",
  "dom/events/non-cancelable-when-passive/non-passive-touchmove-event-listener-on-document.html",
  "dom/events/non-cancelable-when-passive/non-passive-touchmove-event-listener-on-root.html",
  "dom/events/non-cancelable-when-passive/non-passive-touchmove-event-listener-on-window.html",
  "dom/events/non-cancelable-when-passive/non-passive-touchstart-event-listener-on-body.html",
  "dom/events/non-cancelable-when-passive/non-passive-touchstart-event-listener-on-div.html",
  "dom/events/non-cancelable-when-passive/non-passive-touchstart-event-listener-on-document.html",
  "dom/events/non-cancelable-when-passive/non-passive-touchstart-event-listener-on-root.html",
  "dom/events/non-cancelable-when-passive/non-passive-touchstart-event-listener-on-window.html",
  "dom/events/non-cancelable-when-passive/non-passive-wheel-event-listener-on-body.html",
  "dom/events/non-cancelable-when-passive/non-passive-wheel-event-listener-on-div.html",
  "dom/events/non-cancelable-when-passive/non-passive-wheel-event-listener-on-document.html",
  "dom/events/non-cancelable-when-passive/non-passive-wheel-event-listener-on-root.html",
  "dom/events/non-cancelable-when-passive/non-passive-wheel-event-listener-on-window.html",
  "dom/events/non-cancelable-when-passive/passive-mousewheel-event-listener-on-body.html",
  "dom/events/non-cancelable-when-passive/passive-mousewheel-event-listener-on-div.html",
  "dom/events/non-cancelable-when-passive/passive-mousewheel-event-listener-on-document.html",
  "dom/events/non-cancelable-when-passive/passive-mousewheel-event-listener-on-root.html",
  "dom/events/non-cancelable-when-passive/passive-mousewheel-event-listener-on-window.html",
  "dom/events/non-cancelable-when-passive/passive-touchmove-event-listener-on-body.html",
  "dom/events/non-cancelable-when-passive/passive-touchmove-event-listener-on-div.html",
  "dom/events/non-cancelable-when-passive/passive-touchmove-event-listener-on-document.html",
  "dom/events/non-cancelable-when-passive/passive-touchmove-event-listener-on-root.html",
  "dom/events/non-cancelable-when-passive/passive-touchmove-event-listener-on-window.html",
  "dom/events/non-cancelable-when-passive/passive-touchstart-event-listener-on-body.html",
  "dom/events/non-cancelable-when-passive/passive-touchstart-event-listener-on-div.html",
  "dom/events/non-cancelable-when-passive/passive-touchstart-event-listener-on-document.html",
  "dom/events/non-cancelable-when-passive/passive-touchstart-event-listener-on-root.html",
  "dom/events/non-cancelable-when-passive/passive-touchstart-event-listener-on-window.html",
  "dom/events/non-cancelable-when-passive/passive-wheel-event-listener-on-body.html",
  "dom/events/non-cancelable-when-passive/passive-wheel-event-listener-on-div.html",
  "dom/events/non-cancelable-when-passive/passive-wheel-event-listener-on-document.html",
  "dom/events/non-cancelable-when-passive/passive-wheel-event-listener-on-root.html",
  "dom/events/non-cancelable-when-passive/passive-wheel-event-listener-on-window.html",
  "dom/events/non-cancelable-when-passive/synthetic-events-cancelable.html",
  "dom/events/passive-by-default-non-node.html",
  "dom/events/passive-by-default.html",
  "dom/events/pointer-event-document-move.html",
  "dom/events/preventDefault-during-activation-behavior.html",
  "dom/events/relatedTarget.window.js",
  "dom/events/remove-all-listeners.html",
  "dom/events/replace-event-listener-null-browsing-context-crash.html",
  "dom/events/scrolling/iframe-chains.html",
  "dom/events/scrolling/input-text-scroll-event-when-using-arrow-keys.html",
  "dom/events/scrolling/save-iframe-scroll-offset-when-display-none.html",
  "dom/events/scrolling/save-iframe-scroll-offset-when-display-none.sub.html",
  "dom/events/scrolling/scroll-cross-origin-iframes.html",
  "dom/events/scrolling/scroll-cross-origin-iframes.sub.html",
  "dom/events/scrolling/scroll-event-fired-to-element.html",
  "dom/events/scrolling/scroll-event-fired-to-iframe.html",
  "dom/events/scrolling/scroll-event-not-fired-on-ancestor-style-change.html",
  "dom/events/scrolling/scroll-events-fired-once-per-frame-across-display-none.html",
  "dom/events/scrolling/scrollIntoView-in-onscroll-to-sticky.html",
  "dom/events/scrolling/scrollend-event-fired-after-instant-scroll-in-microtask.html",
  "dom/events/scrolling/scrollend-event-fired-after-layout-clamping.html",
  "dom/events/scrolling/scrollend-event-fired-after-sequence-of-scrolls.tentative.html",
  "dom/events/scrolling/scrollend-event-fired-after-snap.html",
  "dom/events/scrolling/scrollend-event-fired-for-mandatory-snap-point-after-load.html",
  "dom/events/scrolling/scrollend-event-fired-for-programmatic-scroll.html",
  "dom/events/scrolling/scrollend-event-fired-for-scroll-attr-change.html",
  "dom/events/scrolling/scrollend-event-fired-for-scrollIntoView.html",
  "dom/events/scrolling/scrollend-event-fired-to-document.html",
  "dom/events/scrolling/scrollend-event-fired-to-element-with-overscroll-behavior.html",
  "dom/events/scrolling/scrollend-event-fired-to-window.html",
  "dom/events/scrolling/scrollend-event-fires-for-repeat-key-ending-after-scroll-container-end-is-reached.html",
  "dom/events/scrolling/scrollend-event-fires-on-visual-viewport.html",
  "dom/events/scrolling/scrollend-event-fires-to-iframe-inner-frame.html",
  "dom/events/scrolling/scrollend-event-fires-to-iframe-window.html",
  "dom/events/scrolling/scrollend-event-for-user-scroll.html",
  "dom/events/scrolling/scrollend-event-handler-content-attributes.html",
  "dom/events/scrolling/scrollend-event-not-fired-after-removing-scroller.tentative.html",
  "dom/events/scrolling/scrollend-event-not-fired-on-no-scroll.html",
  "dom/events/scrolling/scrollend-fires-to-text-input.html",
  "dom/events/scrolling/scrollend-with-snap-on-fractional-offset.html",
  "dom/events/scrolling/visibility-hidden-scrolls.html",
  "dom/events/scrolling/wheel-event-composed.html",
  "dom/events/scrolling/wheel-event-no-scroll-after-prevent-default.html",
  "dom/events/scrolling/wheel-event-transactions-basic.html",
  "dom/events/scrolling/wheel-event-transactions-multiple-action-chains.html",
  "dom/events/scrolling/wheel-event-transactions-target-display-change.html",
  "dom/events/scrolling/wheel-event-transactions-target-elements.html",
  "dom/events/scrolling/wheel-event-transactions-target-move.html",
  "dom/events/scrolling/wheel-event-transactions-target-removal.html",
  "dom/events/scrolling/wheel-event-transactions-target-resize.html",
  "dom/events/shadow-relatedTarget.html",
  "dom/events/webkit-animation-end-event.html",
  "dom/events/webkit-animation-iteration-event.html",
  "dom/events/webkit-animation-start-event.html",
  "dom/events/webkit-transition-end-event.html",
  "dom/events/window-composed-path.html",
  "dom/events/window-event-restored-after-throwing-onerror.html"
]);

// Tests execute synchronously without navigation, input synthesis or frames.
// A reviewed fixture can still expose implementation failures; it is not a pass.
const common = new Set([
  'dom/events/CustomEvent.html',
  'dom/events/Event-constants.html',
  'dom/events/Event-defaultPrevented.html',
  'dom/events/Event-initEvent.html',
  'dom/events/Event-type.html',
]);
// These fixtures use in-page elements parsed before the test script. The
// browser-env script adapter currently starts with a blank document instead.
const npmRealmSensitive = new Set([
  'dom/events/CustomEvent.html',
  'dom/events/Event-initEvent.html',
]);
const npmDocument = new Set([
  'dom/events/Event-defaultPrevented-after-dispatch.html',
  'dom/events/Event-cancelBubble.html',
  'dom/events/Event-returnValue.html',
  'dom/events/EventTarget-dispatchEvent-returnvalue.html',
]);

// Synchronous propagation fixtures need the WPT-authored tree and real Window.
// The current npm adapter aliases Window to its VM context, and the browser-env
// adapter does not load the authored tree; only Chrome can measure these yet.
const chromeDocument = new Set([
  'dom/events/Event-dispatch-bubble-canceled.html',
  'dom/events/Event-dispatch-bubbles-false.html',
  'dom/events/Event-dispatch-bubbles-true.html',
  'dom/events/Event-dispatch-handlers-changed.html',
  'dom/events/Event-dispatch-multiple-cancelBubble.html',
  'dom/events/Event-dispatch-multiple-stopPropagation.html',
  'dom/events/Event-dispatch-omitted-capture.html',
  'dom/events/Event-dispatch-order-at-target.html',
  'dom/events/Event-dispatch-propagation-stopped.html',
  'dom/events/Event-dispatch-reenter.html',
  'dom/events/Event-dispatch-target-moved.html',
  'dom/events/Event-dispatch-target-removed.html',
  'dom/events/Event-stopImmediatePropagation.html',
]);

// Authored DOM is loaded into the independent browser-env document before
// synchronous event scripts run. Exclude the single-test case.
const browserDocument = new Set([
  ...npmDocument,
  ...[...chromeDocument].filter(path => !path.endsWith('Event-stopImmediatePropagation.html')),
]);

// Synchronous fixtures read only the already-parsed document or create their
// own detached nodes. These do not observe the npm adapter's Window alias.
const sharedDocument = new Set([
  'dom/events/Event-dispatch-click.tentative.html',
  'dom/events/EventTarget-this-of-listener.html',
  'dom/events/KeyEvent-initKeyEvent.html',
  'dom/events/label-default-action.html',
  'dom/events/Event-dispatch-other-document.html',
  'dom/events/Event-dispatch-detached-input-and-change.html',
  'dom/events/remove-all-listeners.html',
  'dom/events/Event-propagation.html',
  'dom/events/EventListenerOptions-capture.html',
  'dom/events/event-src-element-nullable.html',
]);
// These fixtures exercise real Window identity or host exception brands, so
// the npm VM adapter cannot yet attribute their result to the implementation.
const browserOnlyDocument = new Set([
  'dom/events/EventTarget-add-listener-platform-object.html',
  'dom/events/window-event-restored-after-throwing-onerror.html',
  'dom/events/EventListener-handleEvent-not-callable-after-caught-exception.html',
  'dom/events/Event-dispatch-throwing.html',
  'dom/events/Body-FrameSet-Event-Handlers.html',
  'dom/events/non-cancelable-when-passive/synthetic-events-cancelable.html',
  'dom/events/event-handler-attribute-replace-preserves-passive.html',
  'dom/events/passive-by-default.html',
  'dom/events/Event-subclasses-constructors.html',
  'dom/events/EventTarget-window-constructor.html',
  'dom/events/window-composed-path.html',
  'dom/events/event-global-replaceable.html',
]);

// A source can have Window and worker variants. Admit only the exact Window
// URL after reviewing the source, rather than inheriting support to workers.
const generatedWindow = new Map([
  ['dom/events/legacy-pre-activation-behavior.window.js', { npm: true, note: 'Synchronous constructed radio event; no parser-time or Window identity dependency.' }],
  ['dom/abort/AbortSignal.any.js', { npm: true, note: 'Chrome uses a real 2-second timer; browser-env uses bounded virtual time.' }],
  ['dom/abort/timeout.any.js', { npm: true, note: 'Chrome tests real timeout ordering and DOMException; browser-env uses bounded virtual time.' }],
  ['dom/events/AddEventListenerOptions-passive.any.js', { npm: true, note: 'Exact pinned source completes its async_test during synchronous dispatch; npm uses a source-specific adapter.' }],
  ['dom/abort/abort-signal-any.any.js', { npm: true, note: 'Exact pinned source and helper use a bounded timer; browser-env uses virtual time.' }],
  ['dom/events/AddEventListenerOptions-once.any.js', { npm: true, note: 'Synchronous once-listener, nested dispatch and removal cases.' }],
  ['dom/events/AddEventListenerOptions-signal.any.js', { npm: true, note: 'Node AbortSignal and VM exception realm are observed; npm outcomes remain provisional.' }],
  ['dom/events/EventTarget-removeEventListener.any.js', { npm: true, note: 'Synchronous null-listener removal on the global event target.' }],
  ['dom/events/Event-dispatch-listener-order.window.js', { npm: true, note: 'Synchronous detached tree and closed-shadow event ordering.' }],
  ['dom/events/event-global-set-before-handleEvent-lookup.window.js', { npm: true, note: 'npm supplies the runtime Window to a separate VM global; outcomes remain provisional.' }],
  ['dom/abort/event.any.js', { npm: true, note: 'Synchronous abort events use Node host constructors; npm results remain provisional.' }],
  ['dom/events/Event-constructors.any.js', { npm: true, note: 'Generated title and constructor error realm are recorded; npm and native outcomes remain provisional.' }],
  ['dom/events/Event-isTrusted.any.js', { npm: true, note: 'Synchronous Event own-descriptor checks.' }],
  ['dom/events/EventTarget-addEventListener.any.js', { npm: true, note: 'Synchronous EventTarget null-listener checks.' }],
  ['dom/events/EventTarget-add-remove-listener.any.js', { npm: true, note: 'Synchronous EventTarget listener removal and dispatch.' }],
  ['dom/events/EventTarget-constructible.any.js', { npm: true, note: 'Synchronous detached EventTarget dispatch and subclassing.' }],
]);

// These exact fixtures were read and need frame or origin support the adapters
// cannot model. Unlike an unreviewed source, this is an explicit veto.
const unsafeSources = new Map([
  ...HELD_LISTENER_SOURCES.map(path=>[path,{npm:'unsupported',browserEnv:'unsupported',chrome:'reviewed'}]),
  ...HELD_NPM_LISTENER_SOURCES.map(path=>[path,{npm:'unsupported',browserEnv:'reviewed',chrome:'reviewed'}]),
  ['dom/events/Event-initEvent.html', { npm: 'unsupported', browserEnv: 'unsupported', chrome: 'reviewed' }],
  ['dom/events/window-composed-path.html', { npm: 'unsupported', browserEnv: 'unsupported', chrome: 'reviewed' }],
  ['dom/events/window-event-restored-after-throwing-onerror.html', { npm: 'unsupported', browserEnv: 'unsupported', chrome: 'reviewed' }],
  ['dom/abort/reason-constructor.html', { npm: 'unsupported', browserEnv: 'unsupported', chrome: 'unreviewed' }],
  ['dom/events/EventListener-addEventListener.sub.window.js', { npm: 'unsupported', browserEnv: 'unsupported', chrome: 'unsupported' }],
]);

function classify(path) {
  const shared = common.has(path);
  const npm = Object.hasOwn(EVENT_WINDOW_BLOBS, path) || (shared && !npmRealmSensitive.has(path)) || npmDocument.has(path) || sharedDocument.has(path);
  const decided = shared || npmDocument.has(path) || chromeDocument.has(path) || sharedDocument.has(path) || browserOnlyDocument.has(path) || unsafeSources.has(path) || path.includes('/crashtests/');
  const absent = decided ? 'unsupported' : 'unreviewed';
  const support = Object.freeze(unsafeSources.get(path) ?? {
    npm: npm ? 'reviewed' : absent,
    browserEnv: shared || browserDocument.has(path) || sharedDocument.has(path) || browserOnlyDocument.has(path) ? 'reviewed' : absent,
    chrome: shared || npmDocument.has(path) || chromeDocument.has(path) || sharedDocument.has(path) || browserOnlyDocument.has(path) ? 'reviewed' : absent,
  });
  let reason;
  if (HELD_NPM_LISTENER_SOURCES.includes(path)) reason = 'npm listener assertion delivery is not verified; native uses a guard.';
  else if (HELD_LISTENER_SOURCES.includes(path)) reason = 'Listener delivery is not verified on local hosts.';
  else if (['dom/events/window-event-restored-after-throwing-onerror.html','dom/events/window-composed-path.html','dom/events/Event-initEvent.html'].includes(path)) reason = 'Listener invocation and assertion delivery are unverified on local hosts.';

  else if (npmRealmSensitive.has(path)) reason = 'Synchronous single-document fixture; npm adapter must reconcile VM and host exception realms.';
  else if (shared) reason = 'Synchronous single-document test; uses testharness and declared local scripts.';
  else if (npm) reason = 'Synchronous event fixture; authored markup precedes test scripts.';
  else if (sharedDocument.has(path)) reason = 'Synchronous document and detached-node fixture without Window identity dependencies.';
  else if (browserOnlyDocument.has(path)) reason = 'Synchronous fixture needs real Window identity or matching exception realms.';
  else if (browserDocument.has(path)) reason = 'Synchronous authored propagation fixture; npm Window identity is not yet modeled.';
  else if (chromeDocument.has(path)) reason = 'Fixture requires host-specific MessageChannel or single-test handling.';
  else if (unsafeSources.has(path)) reason = 'Reviewed fixture requires a frame or substituted cross-origin host; unsupported engines cannot model that context.';
  else if (/\.(?:any|window|worker|sharedworker|serviceworker)\.js$/.test(path)) {
    reason = 'Generated WPT variants, metadata and global types need a reviewed adapter.';
  } else if (path.includes('/crashtests/')) {
    reason = 'Crash test requires separate outcome semantics and host capabilities.';
  } else {
    reason = 'Fixture and its parsing, resources, origin, frames and event-loop needs are not reviewed.';
  }
  const generated = generatedWindow.get(path);
  const variants = generated ? Object.freeze([Object.freeze({
    url: `/${path.replace(/\.js$/, '.html')}`,
    support: Object.freeze(HELD_LISTENER_SOURCES.includes(path) ? {npm:'unsupported',browserEnv:'unsupported',chrome:'reviewed'} : { npm: generated.npm ? 'reviewed' : 'unsupported', browserEnv: generated.browser === false ? 'unsupported' : 'reviewed', chrome: 'reviewed' }),
    reason: HELD_LISTENER_SOURCES.includes(path) ? 'Listener delivery is not verified on local hosts.' : generated.note,
  })]) : undefined;
  return Object.freeze({path, support, reason, ...(variants ? { variants } : {})});
}

export const CASES = Object.freeze(PATHS.map(classify));
