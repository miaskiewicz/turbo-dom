# Stock full DOM WPT runs at 869f0c1e2

All five runs use clean source `869f0c1e285677dbab493d1d51c7a67891d25dd4` and the same frozen 401 source/URL pairs. Selection SHA-256: `2a3bf3127e6f7b9f613343575af7e1a3c84dcf49a84ec6f905dbd7c4712722c3`. The pinned WPT checkout is `e4262470e942d456c363f674c6b5eec749845aca`. Chrome 158 ran once, followed sequentially by npm Chrome mode, Rust browser-env Chrome mode, npm spec and Rust spec. No opt-in Observable host, held overlay, source patch or expectation rewrite was used.

| Stock run | Complete | Unsupported | Timeout | Harness error | Completed named pass / fail |
| --- | ---: | ---: | ---: | ---: | ---: |
| Chrome 158 oracle | 274 | 0 | 0 | 127 | 5,813 / 313 |
| npm chrome-158 | 387 | 14 | 0 | 0 | 46,510 / 452 |
| Rust chrome-158 | 400 | 0 | 1 | 0 | 46,165 / 319 |
| npm spec | 386 | 15 | 0 | 0 | 46,600 / 357 |
| Rust spec | 396 | 0 | 5 | 0 | 34,458 / 224 |

These are named WPT subtests, not counts of internal assertion calls. Adapted/virtual/classic/frame host models remain provisional. Missing variants are not passes. Spec reports score the original WPT expectations with no Chrome input or deviation suppression; all observed statuses and variant-level timeouts remain separate. A native timeout produced no named partial results, so no fictitious per-subtest timeout/not-run rows were added.

Chrome's 127 rejected receipts remain **harness errors**, with every original row kept. In 126, the Playwright/CDP returned body hash exactly matches Windows-1252 decoded text re-encoded as UTF-8 rather than original resource bytes. The other is `ParentNode-querySelectorAll-removed-elements.html`, whose response bytes match but which requests undeclared `/dom/nodes/foo.jpg`. The archive contains the full diagnostic. No saved receipt is repaired, relabeled or certified by that analysis. Chrome's diagnostic raw outcomes across all rows are 46,729 pass / 319 fail; those untrusted rows do not enter qualified comparisons.

Only Chrome-mode candidates were compared with Chrome. Raw status pairs on valid complete delivery rows retain baseline WPT failures: Rust has 6,126/6,126 matching statuses across 274 variants, including 313 pairs where both fail WPT; npm has 5,940/6,040 matching statuses across 260 variants, including 312 both-fail pairs. These are raw/provisional pairs, not full parity certification. Qualified comparator reports preserve stricter exclusions and host-model caveats. Spec candidates were not compared with Chrome.

The 14 npm Observable rows in each mode stop as unsupported because the stock runtime is absent. Spec also omits `Event-dispatch-order-at-target.html`: the stock MessageChannel host check compares constructor identities across environments, rejecting genuine isolated spec constructors. Its five subtests were not scored. Original rows remain unchanged; later repair evidence must be separate.

Rust Chrome times out on `Range-mutations-deleteData.html`. Rust spec times out on `Range-mutations-appendData.html`, `Range-mutations-deleteData.html`, `Range-mutations-insertData.html`, `Range-mutations-splitText.html` and `Range-set.html`. Original inner/outer budgets, timings, cleanup facts and mode receipts are retained. The source and limits were not changed or rerun to remove these failures.

Parser and CSS addons were rebuilt from this source in this isolated checkout, as were the four native probes through the controlled incremental Cargo target. Unchanged native Rust inputs reused cached outputs. Binaries were frozen read-only; source state, generated inputs and binary hashes were checked. The authored loader/types were restored byte-for-byte after NAPI code generation; generated versions and logs remain in the archive. One initial NAPI CLI syntax rejection occurred before compilation or WPT execution; that attempt is kept separately. Successful commands used the corrected option syntax. No other checkout's linked addons were overwritten.

`raw-files.json.gz` is a JSON map from relative path to exact UTF-8 file contents. It includes all five reports and full journals, strict scores, Chrome-mode comparisons, raw status pairs, every failure, exact command arrays, preflight/frozen list, build/source/SDK/generated/dependency closure identities, logs and before/after hashes. Mach-O/native addon binaries are not committed; their read-only local copies remain under `/private/tmp/stock-dual-mode-869f0c1e2/artifacts`, and all hashes are saved. The local build record is not an independent or fully hermetic build attestation.

Verify packed bytes and all saved report/journal hashes without launching a browser:

```sh
python3 verify.py
```

For a fresh run, prepare a clean checkout of the exact source above, locked Node dependencies, the reviewed generated V8/tiny-skia inputs and patched SDK, pinned Chrome 158 and Playwright Core. Supply local paths and a new output directory:

```sh
python3 reproduce.py --repo /path/to/clean/source \
  --out /private/tmp/new-stock-proof --wpt /private/tmp/wpt-e4262470 \
  --target /private/tmp/turbo-dom-wpt-target --sdk /path/to/reviewed/sdk \
  --chrome /path/to/pinned/Chrome158 --playwright /path/to/playwright-core
```

This performs fresh stock builds and all five runs. Exact local commands and inputs from this recording are in the archive. A later source or wire-proof fix needs a separately named clean run and evidence; it must not alter this snapshot.
