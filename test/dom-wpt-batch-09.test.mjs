// npm test entry for the per-URL dom-wpt batch 9 regression gates.
//
// Each per-URL regression gate lives next to its selection/baseline/chrome
// JSON under harness/dom-wpt/ (flat layout, sibling to the dom-401.* /
// dom-next50.* model). This file imports them so node --test 'test/*.mjs'
// discovers them.

import '../harness/dom-wpt/dom-events-eventlistener-handleevent-cross-realm.test.mjs';
import '../harness/dom-wpt/dom-events-eventlistener-incumbent-global-1.sub.test.mjs';
import '../harness/dom-wpt/dom-events-eventlistener-incumbent-global-2.sub.test.mjs';
import '../harness/dom-wpt/dom-events-event-global-extra.window.test.mjs';
import '../harness/dom-wpt/dom-events-event-global-is-still-set-when-coercing-beforeunload-result.test.mjs';
import '../harness/dom-wpt/dom-events-event-global-is-still-set-when-reporting-exception-onerror.test.mjs';
import '../harness/dom-wpt/dom-events-event-listener-not-fully-active-adopted-node.test.mjs';
import '../harness/dom-wpt/dom-events-event-listener-not-fully-active-callback.test.mjs';
