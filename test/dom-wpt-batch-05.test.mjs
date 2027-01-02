// npm test entry for the per-URL dom-wpt batch 5 regression gates.
//
// Flat per-URL layout under harness/dom-wpt/ (sibling of dom-401.* /
// dom-next50.* / batch-09). This file imports each per-URL .test.mjs so
// node --test 'test/*.mjs' discovers them.

import '../harness/dom-wpt/dom-events-preventDefault-during-activation-behavior.test.mjs';
import '../harness/dom-wpt/dom-events-shadow-relatedTarget.test.mjs';
import '../harness/dom-wpt/dom-nodes-Document-contentType-contentType-xhr_responseType_document.test.mjs';
import '../harness/dom-wpt/dom-nodes-moveBefore-custom-element-move-reactions.test.mjs';
import '../harness/dom-wpt/dom-nodes-moveBefore-focus-preserve.test.mjs';
import '../harness/dom-wpt/dom-nodes-moveBefore-modal-dialog.test.mjs';
import '../harness/dom-wpt/dom-nodes-moveBefore-relevant-mutations.test.mjs';
import '../harness/dom-wpt/dom-nodes-moveBefore-slotchange-events.test.mjs';
