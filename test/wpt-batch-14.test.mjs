// npm test hook for WPT Batch 14: aggregate all per-URL gates under
// harness/dom-wpt/ matching `dom-nodes-movebefore-movebefore-into-disconnecting-subtree-iframe`
// and friends, so `npm test` runs them alongside the existing suite.
// The actual gate logic lives in each sibling `<slug>.test.mjs` and the
// shared `harness/dom-wpt/batch-14-runner.mjs`.
import '../harness/dom-wpt/dom-nodes-movebefore-movebefore-into-disconnecting-subtree-iframe.test.mjs';
import '../harness/dom-wpt/dom-nodes-movebefore-throws-exception.test.mjs';
import '../harness/dom-wpt/dom-nodes-node-creation-realm.test.mjs';
import '../harness/dom-wpt/dom-nodes-node-realm-adoption-after-frame-removal.test.mjs';
import '../harness/dom-wpt/dom-nodes-node-realm-mixed-across-adoption.test.mjs';
import '../harness/dom-wpt/dom-nodes-node-realm-preserved-across-adoption.test.mjs';
import '../harness/dom-wpt/dom-nodes-node-realm-preserved-across-frameless-adoption.test.mjs';
import '../harness/dom-wpt/dom-nodes-query-target-in-load-event.test.mjs';
