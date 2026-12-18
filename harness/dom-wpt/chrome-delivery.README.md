# Chrome resource delivery evidence

`resources` always means the original, preflight-approved WPT bytes. It is not
the SHA-256 of every HTTP response. Chrome appends the reviewed result observers
to `resources/testharness.js`, and generated Window/worker entries have no
upstream document bytes.

Every Chrome route reports schema 2 `chromeDelivery` separately. Public CDP
`Fetch.getResponseBody` captures base64 network response-body bytes at the
response stage, before HTML/script charset decoding. It records full response
URLs, main-frame navigation identity, original headers/media types, statuses,
lengths, capture IDs, and hashes. Each response continues through
`Fetch.continueRequest` without header/body overrides. Server-side planned buffers
cannot replace browser observations. Renderer `Response.body()` text is never
re-encoded or treated as original bytes: unlabelled classic documents can decode
scripts as Windows-1252 even when their network bytes were UTF-8.

For the instrumented helper, the observed original-prefix hash must match
`resources`, and the observed appended-suffix hash must match this checkout's
fixed collector. Full bytes must match the separate transformation plan.
Generated entries have separate planned and observed hashes. `notObserved`
identifies declared resources whose bodies were not captured before WPT
completion; it does not claim that they were never requested. The init-script
hash identifies the exact `addInitScript` input, not an HTTP-body observation.

All five serving routes use this contract: authored HTML, generated Window,
XML/XHTML, abort-any Window, and dedicated worker. Dedicated-worker helper loads
in both Window and worker are retained as separate observations. Only the usual
404 favicon response may be ignored.

Battery ingestion, comparison, failure attribution, and coverage inventory reject
missing or invalid delivery evidence. Schema 1 renderer-text reports stay unchanged and unverified;
original resource hashes alone do not prove the instrumented bytes. A complete
instrumented run is not an untouched-WPT run, independent execution attestation,
or proof that observers have no effect on a fixture. Response-stage observation
pauses delivery while reading bytes, so it does not certify untouched transport
timing. These local serving routes send uncompressed bodies; the hashes do not
claim compressed HTTP wire octets or transfer framing. It does not change content, charset headers, or HTML metadata.

The retained five-route control includes UTF-8 and unlabelled classic HTML plus both frozen open/closed query variants and uses the pinned Chrome 158 executable and pinned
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

The optional `chrome-wire-charset.test.mjs` mechanism control compares observed
and unobserved browser runs. It checks Windows-1252/UTF-8 page and worker values,
raw bytes including invalid UTF-8, and the known difference between renderer text
hashes and raw network hashes. It is not an additional WPT variant.
