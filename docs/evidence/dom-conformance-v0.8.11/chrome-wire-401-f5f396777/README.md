# Fresh full Chrome raw-wire oracle

Clean source `f5f396777ae7e15fb636d24b886833350330e63e`, pinned Chrome `158.0.8127.88` executable SHA-256 `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`, pinned WPT `e4262470e942d456c363f674c6b5eec749845aca`. Same frozen 401 source/URL pairs and selection SHA-256 `2a3bf3127e6f7b9f613343575af7e1a3c84dcf49a84ec6f905dbd7c4712722c3`.

All **401 variants complete**. All raw-wire receipts validate. **Zero delivery errors, harness errors or timeouts.** All **47,048 named WPT subtests** are retained: **46,729 pass / 319 fail**. WPT failures are not suppressed or relabeled. The oracle took 444 seconds after a 51-second resource preflight. CDP response interception affects timing; this is source/delivery evidence, not a performance result or full standards certification.

This separately named run uses the reviewed raw-byte protocol and exact source-pinned absent-image manifest. It keeps existing HTTP headers, charset and missing-image behavior. `ParentNode-querySelectorAll-removed-elements.html` records the real narrowly admitted Image GET 404 for absent `foo.jpg`; it receives no fake image. The original 869 stock archive remains unchanged, including all 127 rejected receipts. Hashes of all five original stock reports and journals were checked.

The browser fixtures run only in the pinned vendor Chrome executable. No local Chrome build or independent reproducible-build attestation is claimed. Node, Playwright, source/helper and executable hashes, exact command arrays, preflight/frozen list and before/after source state are retained. The parser/CSS addons loaded by planning imports are recorded but do not execute the Chrome fixtures and were not rebuilt for this Chrome-only run. Source was clean and fixed for the full execution.

Honest comparison attempts against prior source-869 npm/Rust Chrome-mode reports both exit 1 with `common WPT selection mismatch`. The frozen source/URL digest is equal, but their source-bound preflight plan hashes differ. Exact arguments, source/report/plan hashes and stderr are saved. No source identity, mode field or plan hash was rewritten. No cross-commit parity tally is claimed; fresh candidate runs must use the same source-bound checkpoint/plan.

`raw-files.json.gz` is a JSON map of exact UTF-8 raw files: the full report and journal, raw request receipts including missing-image proof, commands, summaries, source/build-input identities, preflight, validation and guarded comparison refusals. Verify without launching Chrome:

```sh
python3 verify.py
```

Reproduce in a clean checkout of the exact source above with locked Node dependencies and reviewed pinned tools. Choose a new output directory:

```sh
python3 controller.py --repo /path/to/clean/source \
  --out /private/tmp/new-wire-oracle --wpt /private/tmp/wpt-e4262470 \
  --chrome /path/to/pinned/Chrome158 --playwright /path/to/playwright-core \
  --source f5f396777ae7e15fb636d24b886833350330e63e
node validate.mjs /path/to/clean/source /private/tmp/new-wire-oracle
```

The optional third validator argument is a local old-stock output directory; its extra old-stock hash check requires the local `03587ede5` history. Fresh-oracle verification itself needs no old run or header normalization.
