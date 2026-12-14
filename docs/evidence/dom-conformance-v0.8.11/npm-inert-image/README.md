# Synchronous npm HTMLCollection fixture

The exact authored `dom/nodes/Element-children.html` fixture was run with the npm worker and Chrome for Testing 158.0.8127.88. Both hosts completed with the same two subtest names. Chrome passed both; npm failed both. The failures remain visible: `HTMLCollection.item("foo")` did not yield an element, and the collection did not expose inherited `hasOwnProperty`. Later assertions in each subtest are not independently validated. The fixture uses four bare images and two detached non-HTML image elements, none with a resource URL; the exact-source preflight allows only that reviewed inert case.

The WPT checkout was at `e4262470e942d456c363f674c6b5eec749845aca`. `smoke.json` SHA-256: `2652187ef5e9606669782c1b6cc6fc25760b377703b10a0ad8a3c66aa74406be`; it contains the source hash, both raw outputs, the Chrome executable hash, and the Node version. The fixture hash is pinned in `harness/dom-wpt/cohorts/nodes-npm-authored.mjs`. The local parser addon was `4f7de29ee31a0a31cef3a9f0c60b7ac18d31347ea4cf32d60810dd5231da3a8a`; this hash identifies the binary used, not its build source.

Run `nodes-npm-authored-worker.mjs WPT_ROOT SOURCE` and `chrome-worker.mjs WPT_ROOT SOURCE CHROME PLAYWRIGHT`, then compare harness completion and ordered subtest names and statuses. This targeted smoke does not claim a full battery run.
