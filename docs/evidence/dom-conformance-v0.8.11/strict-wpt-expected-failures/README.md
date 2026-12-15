# Current-standard expected WPT failures

Strict mode follows current DOM/HTML standards. The original WPT source and every raw status remain unchanged. `harness/dom-wpt/strict-expected-failures.json` now identifies reviewed conflicts separately as **EXPECTED FAIL**. This changes reporting, not runtime behavior, WPT assertions, pass counts, or raw failure counts.

The PI list contains 189 exact subtests of `dom/nodes/processing-instruction-attributes.html` at WPT revision `e4262470e942d456c363f674c6b5eec749845aca`: 132 XML Name setter assertions and 56 XML Char value assertions tied by the WPT source to [DOM PR 1524](https://github.com/whatwg/dom/pull/1524), plus one quoted-greater-than HTML parser assertion. This is an exact list, not a prefix or blanket PI exemption. Two further exact click-cancellation cases have their own current-HTML reason and evidence. Additional disputes require their own source/standards review and a new pinned manifest hash.

The [DOM snapshot dcd2afda](https://dom.spec.whatwg.org/commit-snapshots/dcd2afda27250eb3e76b1c1b0a80d4ab4625bf56/#dom-processinginstruction-setattribute) checks a valid attribute local name and contains no XML Char value check in the PI setter. The [HTML snapshot 36250a2a](https://html.spec.whatwg.org/commit-snapshots/36250a2a85b308a1bf165497ef180b3047814198/#processing-instruction-data-state) ends PI data upon greater-than, including inside quotes. Both snapshots were read on 2026-12-15. The PR page was inaccessible through the web tool; its current merge state is not asserted. The WPT-cited proposed rules are not substituted for the retrieved standards. `standards-review-v1.json` records this manual interpretation and its limits.

## Exact evidence and reporting

Each manifest variant pins the WPT revision, source and all helper-resource hashes, exact variant URL, and the complete named-subtest set. Each expected case pins its full name, status 1, exact failure-message SHA-256, and reason. A compiled manifest SHA-256 plus hashes of the standards review, prior case analysis, and independent current-standard behavior tests prevent silent drift. The PI behavior tests stay separate from WPT scoring and continue to test both modes. The click review pins its separate fresh Chrome control, original probe/collector source and current-HTML interpretation.

Only an attested complete spec-mode result from npm or browserEnv can match. A status 0 result for a listed case is **XPASS**. A different failure message is **UNEXPECTED FAIL**. Missing cases, duplicate names, changed source/revision, missing proof, or stale proof fail closed. Unverified adapters cannot borrow expected-failure status. Chrome mode does not use this list or change its comparator.

`counts` and `observedCounts` keep their previous raw meanings. `expectations.counts` adds `rawFail`, `expectedFailures`, `unexpectedFailures`, `unexpectedPasses`, `unverifiedCases`, and `otherNonPass`. Every subtest retains its original numeric `status`, raw `outcome`, and message; its separate `classification` supplies the label. An incomplete or unsupported run cannot be accepted.

Normal report generation still prints JSON without enforcing residual failures:

```sh
node harness/dom-wpt/battery-spec-report.mjs candidate-spec.json
```

Use the explicit gate to reject unexpected failures, XPASS, non-pass statuses or unverified/incomplete outcomes:

```sh
node harness/dom-wpt/battery-spec-report.mjs candidate-spec.json --check
```

Stale or missing evidence fails in either command. `--check` preserves JSON output and exits 1 when the report is not accepted. EXPECTED FAIL is not a claim that the original WPT assertion passed.

## Frozen baseline replay

Reprocessing the unchanged `full-mode-bc12ae6ec` reports yields:

| Runtime, strict mode | Raw fail | EXPECTED FAIL | Unexpected fail | XPASS |
| --- | ---: | ---: | ---: | ---: |
| Rust browserEnv | 208 | 191 | 17 | 0 |
| npm | 261 | 189 | 72 | 2 |

The 191 reviewed identities are 189 PI cases plus two click cases. Current HTML canceled activation checks the input's current type. The WPT click listeners change it to Date before cancellation, so neither the Checkbox nor Radio restoration branch runs. Frozen native and fresh Chrome agree on the resulting checked state, while the two WPT assertions require restoration. The separate [click standards/control review](click-activation-standards-v1.json) records exact source and control identities. Frozen npm incorrectly restored state and passed those assertions; its two XPASS remain visible rather than being relabeled as expected failures. A runtime repair and fresh execution must be validated separately.

These are classifications of previously executed reports, not a new battery run. The old archive and its raw 208/261 counts are untouched. The bounded test fixture retains the exact 755-row PI results, mode evidence and full-report hashes for both runtimes. Negative tests cover source/name/revision drift, wrong modes, changed failure messages, missing proof, unverified adapters, XPASS and the CLI gate.


## Gate and proof limits

The normal feature commit hook passed 2,336 tests: 2,333 pass, zero ordinary failures, one skip and two existing TODOs. Coverage printed 100% lines/functions and 97.51% branches. The 91 related harness checks passed 89 with two explicit optional native-fixture skips. `validation-manifest-v1.json` retains source/artifact hashes and compressed logs, including three initial package-dependency preflight failures before the unchanged normal hook passed. Exact frozenbc12 parser/CSS addons and an existing WASM package were reused; the genuine reviewed Promise147 host was required. No runtime source, native source, SDK, WPT assertion, or coverage threshold changed. This does not claim a fresh native build, a fresh full 401 run, or complete standards conformance.
