# Chrome resource delivery evidence

`resources` always means the original, preflight-approved WPT bytes. It is not
the SHA-256 of every HTTP response. Chrome appends the reviewed result observers
to `resources/testharness.js`, and generated Window/worker entries have no
upstream document bytes.

Every Chrome route now reports `chromeDelivery` separately. It records full
response URLs, main-frame navigation identity, media types, statuses, lengths, and hashes read from Playwright
`Response.body()`. Server-side planned buffers cannot replace those observations.
For the instrumented helper, it also records the observed original-prefix hash
and the observed appended-suffix hash. The prefix must match `resources`; the
suffix must match this checkout's fixed collector. The full body must match the
separately recorded transformation plan. Generated entries have their own planned
and observed hashes. Declared but unrequested resources are listed explicitly.
The init-script hash identifies the exact input passed to `addInitScript`; it is
not claimed as an HTTP-body observation.

All five serving routes use this contract: authored HTML, generated Window,
XML/XHTML, abort-any Window, and dedicated worker. Dedicated-worker helper loads
in both Window and worker are retained as separate observations. Only the usual
404 favicon response may be ignored.

Battery ingestion, comparison, failure attribution, and coverage inventory reject
missing or invalid delivery evidence. Old reports stay unchanged and unverified;
original resource hashes alone do not prove the instrumented bytes. A complete
instrumented run is not an untouched-WPT run, independent execution attestation,
or proof that observers have no effect on a fixture.

The retained five-route control includes both frozen open/closed query variants and uses the pinned Chrome 158 executable and pinned
WPT resource hashes. Its source hashes bind the capture code. Regenerate it with:

```sh
node harness/dom-wpt/chrome-delivery-proof.mjs "$WPT_TEST_ROOT" "$WPT_CHROME" "$PLAYWRIGHT_CORE" > /tmp/chrome-delivery-control.json
```

Review that output before replacing `fixtures/chrome-delivery-control.json`.
The optional real-browser negative test changes response bytes through browser
routing, while leaving original disk hashes and all WPT rows unchanged:

```sh
node --test harness/dom-wpt/chrome-delivery.test.mjs harness/dom-wpt/chrome-delivery-negative.test.mjs
```

Set the three variables above to run the browser test. Prefix edits, extra suffix
code, and a foreign collector must all fail delivery validation. Comparator tests
also reject lost or duplicate rows. `test-support/chrome-delivery-fixture.mjs`
creates synthetic metadata solely for unit inputs; it is not execution evidence.
