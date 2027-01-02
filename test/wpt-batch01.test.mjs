// `npm test` entrypoint for the Batch-1 WPT regression gate. The per-slug
// test files live at `harness/dom-wpt/<slug>.test.mjs`; importing them
// here registers their `test(...)` declarations with Node's test runner
// so `node --test test/*.mjs` discovers all 8 WPT URLs.
//
// Baseline semantics: PASS stays PASS. Any lane status drift fails the
// gate; a real fix keeps the baseline, an upgrade (fail→pass, timeout→pass)
// must land with a refreshed baseline from `node harness/dom-wpt/batch01-record.mjs`.

import "../harness/dom-wpt/dom-nodes-nodelist-static-length-getter-tampered-1.test.mjs";
import "../harness/dom-wpt/dom-nodes-nodelist-static-length-getter-tampered-2.test.mjs";
import "../harness/dom-wpt/dom-nodes-nodelist-static-length-getter-tampered-3.test.mjs";
import "../harness/dom-wpt/dom-nodes-nodelist-static-length-getter-tampered-indexof-1.test.mjs";
import "../harness/dom-wpt/dom-nodes-nodelist-static-length-getter-tampered-indexof-2.test.mjs";
import "../harness/dom-wpt/dom-nodes-nodelist-static-length-getter-tampered-indexof-3.test.mjs";
import "../harness/dom-wpt/dom-nodes-parentnode-replacechildren.test.mjs";
import "../harness/dom-wpt/dom-events-body-frameset-event-handlers.test.mjs";
