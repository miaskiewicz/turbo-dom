# Selection boundaries and range spelling

Issues #686 and #689 are fixed locally in this batch.

Selection now models the final line-break caret boundary. A final BR or
preserved newline has a before-caret, but no extra after-caret; an invisible
terminal BR supplies no visible caret. Earlier breaks still emit their real
newlines. This fixes paragraph/BR text and range endpoints without blindly
trimming output. All 87 fresh pinned Chrome boundary cases and all 12 scoped
Selection tests pass; one unchanged developer probe stays ignored.

npm range controls now format their bounded decimal result after exact step
decisions. The integer grid fast path stays intact. Chrome mode matches fresh
fraction/integer precision, notation, leading fractional zeros, carry, signed
zero and finite/subnormal controls. Strict mode retains an already valid
in-range spelling. The independent profile decision and original/fresh
controls are in the conformance registry. Five new tests, 68 old grid tests,
and all 15 old serialization follow-up controls pass. The new formatter has
measured 76/76 lines, 34/34 branches and 5/5 functions covered by unit tests.

Three original pinned WPT sources add seven subtests. Both npm parser adapters
pass all seven in both profiles. Native and pinned Chrome pass six and retain
the same exact failure in the upstream tentative stringifier test. That test
itself notes the unresolved specification; its expectation is not rewritten.
Exact status/message gates reject changed failures and unexpected passes.
No stable normative Selection fact or WPT pass is inferred from that failure.
These additional HTML/Selection cases stay outside the DOM-only denominator.

The first native WPT adapter assigned a full HTML document to body.innerHTML,
which misplaced head whitespace. The final real native host parses the whole
script-stripped fixture as a document before executing original assertions.
It then matches Chrome's exact tentative failure. Raw early reports remain in
the local evidence directory; the committed final reports use the fixed host.

Strict native Clippy, core profile checks, repository complexity gates and an
ordinary npm native addon build passed. Prior WASM parser bytes are retained;
new runtime code runs through both real parser adapters. Full npm commit-gate
results are recorded separately after the gate completes. No V8 fork change,
PR, tag or publication is made. No unmeasured full-native 100% coverage claim
is made.
