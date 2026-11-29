# Select-fragment Chrome 158 control (#553)

The historical html5lib fixture `vendor/html5lib-tests/tests_innerHTML_1.dat`
expects the select-context input `<input><option>` to omit the input. Actual
Stable Chrome for Testing 158.0.8127.88 instead produces sibling HTML input and
option elements, matching the observed npm parser. The fixture itself was not
edited or relabelled. At the user's explicit direction, the harness skips only
that exact file/context/input/expected-output case, with a comment pointing here.
The prior result (1782 passed, one legacy difference, eight skipped) is preserved;
the new result is 1782 passed, zero failed and nine skipped. The conformance
threshold remains unchanged, and an additional control verifies the other 80
cases in that file still execute.

The exact seven-case Chrome receipt is
`crates/turbo-dom/tests/fixtures/select_fragment_chrome158.json` (SHA-256
`722e3836699f4225577e186e51b82f85581643130d3646296e1fb4616cb291bf`). Its
formatted probe and collector are `scripts/select-fragment-stable-probe.js`
and `scripts/select-fragment-stable-control.mjs`; their recorded SHA-256 values
are `ecbd5e2e7c7a1a6299ff8288f79ce241e6ce9dcd6a1aaceb486184bfe9054881`
and `478bcc5d514707adf999cb3bfc04704b583b5e04b34588226c5f1093506499e4`.
The receipt records desktop Stable mac-arm64, executable SHA-256
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`, and
runtime V8 15.8.62.31. Recheck official Stable metadata before new recordings.

Both `Tree::set_inner_html` and `Tree::create_contextual_fragment_utf16`
matched all seven recursive structures and serialization. Browser-env matched
all seven using the actual built V8 in normal and snapshot startup. The first
browser-env test attempt was a harness syntax error caused by a formatted
trailing semicolon; it is retained at
`.evidence/chrome158/select-fragment-control/browser-env-first.log`, and the
source was corrected without changing the control.

Fresh explicit native and WASM web parser artifacts were built offline in
`.evidence/chrome158/select-fragment-backends-build/` from the archived source
commit recorded there (`927b048dacbdeb85a85dac931799e832e3bfe9a9`). Its
production parser source is unchanged from the clean producer gate's
`6f14eddacd0308f53fcd3c2972075de9a1d0b73c`; the intervening commit changes only
restart documentation. The separately built artifacts have SHA-256:

- native addon `3139463f164f795c4c4e8e8a29bf8be2a4adc84a59fa240e611a88e50cfd969d`;
- WASM web glue `90e91d45926c9f3e1b0537fc0e8b7dc9012f3d25ef32b1da4fba2ca03d073b81`;
- WASM binary `0b44a2b77807a8212bb54250c421bc8cf44b59eb68a439d29fafa25dcbb02f56`.

`tools/parity/select_fragment_backends.test.mjs` loads these backends explicitly,
requires exact artifact hashes and compares all seven trees per backend with no
skips. All 14 passed; log SHA-256
`6c9165815fc5488fa399ecc5101e3f4b937ff55ef664acf830229c5695110b96`.
Its independent serializer is deliberately limited to these ASCII/HTML cases;
the full recursive tree comparison is the primary assertion. This evidence does
not establish all fragment contexts or full HTML parser parity.
