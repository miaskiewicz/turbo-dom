# Bounded npm XML assertion delivery

Commit `b9c4fd630fe3b43148478eca1a24e24b25c60581`, based on `2445fd86a`,
adds a canonical assertion receipt for exactly
`dom/nodes/Element-childElement-null-xhtml.xhtml`. Its original WPT source,
assertions and three resource hashes are unchanged. The route remains an adapted,
provisional split-Window XML host. Other XML sources are not promoted.

The existing shared factory is unchanged. Before fixture execution, the host
captures engine roots and the helper's canonical publications through its private
function argument. It checks thirteen actual thrown failures and eight registration
identities before and after the original fixture. Consumers also require the exact
source, variant and three original resources. Missing or invalid proof yields a
harness error while keeping all original result rows and observed completion.
The two private helper hooks are explicit instrumentation, not WPT assertion edits.

The packet retains eight actual worker runs on the clean committed source, four
per policy. The two healthy runs keep the original `Null Test` pass. Neutralizing
`assert_equals` is exercised twice per run; the original row still passes in each run, but
invalid canonical evidence causes a harness error. Dropping `test` is exercised
once per run and preserves the original no-tests harness failure. A real DOM getter
fault is exercised once per run and remains an original WPT failure with valid
assertion proof. The consumer retains that failure as `windowHostFail`, not a pass.
All eight runs retain actual mode controls. No parser, backend or Observable opt-in
was added to this XML host.

Twelve focused checks pass with zero skips, including the eight real workers.
The existing consumer subset has 63 passes and two explicit optional skips; those
skips are not live evidence. The normal required hook has 2,514 tests: 2,511 pass,
zero failures, one skip and two existing TODOs. Coverage is 100% lines/functions
and 97.38% branches. Earlier diagnostic controls are retained: the initial test
incorrectly expected successful completion after dropping every registration;
the corrected test checks the real no-tests failure instead.

This targets the assertion-neutralization mechanism recorded for the same XML
source in both modes by the historical bc12 sweep. The old archive and its twelve
npm escape counts remain unchanged. The other ten historical npm slots are not
replayed or repaired by this patch. No full401, complete helper-family, continuous
body-integrity or sandbox certification is claimed. Temporary mutations restored
before measurement remain outside the shared final-state proof. SAXES parsing,
Window adaptation, clock and foreign-realm limits remain unchanged.

`controls.json.gz` holds full worker outputs, private preload text, call witnesses
and mode traces. `clean-capture.json.gz` records identical clean source identities
before and after the final capture. The packet also keeps thirteen relevant source
files, the original three WPT resources, logs and the historical scope extract.
Existing local native payloads are reused by hash. No native build or current
binary-to-source attestation is claimed. No running frozen checkout was changed.

Verify bytes and semantics without running saved programs:

```sh
python3 verify.py --source /path/to/this/checkout
```

Replay in a separate checkout with the recorded local payloads, pinned WPT tree
and a fresh output directory:

```sh
WPT_ROOT=/path/to/wpt WPT_TEST_ROOT=/path/to/wpt \
WPT_XML_ASSERTION_PROOF_OUT=/fresh/output \
node --test harness/dom-wpt/npm-xml-assertion-guard.test.mjs \
  harness/dom-wpt/npm-xml-worker.test.mjs
```
