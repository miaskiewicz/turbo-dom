# Frozen full DOM WPT runs at bc12ae6ec

Fresh Chrome 158 and four sequential candidate runs use clean source `bc12ae6ec3988a9a7b1d0eb2c55c0d9cb55a2530`, the same frozen 401 source/URL pairs and exact same source-bound preflight bytes. Selection SHA-256: `2a3bf3127e6f7b9f613343575af7e1a3c84dcf49a84ec6f905dbd7c4712722c3`. WPT revision: `e4262470e942d456c363f674c6b5eec749845aca`. No WPT assertion patch, expectation rewrite or mutation sweep was used for this baseline. Earlier stock/f5 archives remain unchanged.

| Run | Complete | Unsupported | Timeout | Harness error | Completed named WPT pass / fail |
| --- | ---: | ---: | ---: | ---: | ---: |
| Chrome 158 oracle | 401 | 0 | 0 | 0 | 46,729 / 319 |
| npm chrome-158 | 387 | 14 | 0 | 0 | 46,590 / 372 |
| Rust chrome-158 | 401 | 0 | 0 | 0 | 46,729 / 319 |
| npm spec | 387 | 14 | 0 | 0 | 46,701 / 261 |
| Rust spec | 401 | 0 | 0 | 0 | 46,840 / 208 |

These are named subtests, not counts of internal assertion calls. Missing variants are not passes. Spec reports score original WPT expectations without Chrome input and keep every observed status. Variant-level timeout is separate; no partial named result is invented when a timed-out process returns none. Unsupported reasons and all non-pass groups are retained verbatim.

Qualified Chrome comparisons and raw status pairs have different scopes:

| Candidate | Qualified match / differ | Excluded / uncomparable variants | Provisional observations | Raw same / different status | Both WPT fail |
| --- | ---: | ---: | ---: | ---: | ---: |
| npm chrome-158 | 185 / 1 | 14 / 15 | 45,055 | 46,897 / 65 | 313 |
| Rust chrome-158 | 1,686 / 0 | 0 / 15 | 43,641 | 47,048 / 0 | 319 |

Comparator totals preserve each host caveat and any adapter-confounded heuristic separately in the JSON report. Raw status pairs retain Chrome WPT failures and unpaired rows; raw agreement does not certify a complete host or DOM. Mode controls prove the selected policy only at their measured contexts. Inventory and scoped negative controls do not certify every route.

Parser/CSS addons and all four native probes were rebuilt from this checkout. Only source mtimes were advanced to force own-package relinks after shared-target aliases; compiler package paths and source hashes were checked. Authored NAPI loader/type files were restored byte-for-byte after generation. Binaries were copied read-only and hashed before/after all runs. Build logs, generated inputs, SDK hashes, dependency closure and exact command arrays remain saved. This is controlled local incremental build evidence, not independent or fully hermetic build attestation.

`raw-files.json.gz` is a JSON map of relative filenames to exact UTF-8 bytes. It retains all five reports and full journals, strict scores, qualified comparisons, raw status pairs, every failure, preflight/frozen list, source/build hashes and logs. Native binaries are not committed; hashes and read-only local copies remain under `/private/tmp/full-mode-bc12ae6ec/artifacts`.

Run `python3 verify.py` to check archive bytes and all five saved report/journal hashes without execution. To repeat semantic validation, unpack the JSON map to a fresh directory, then run `node validate.mjs /path/to/clean/source /path/to/unpacked`. The source must have the recorded dependencies available. `controller.py` records the full build/run procedure; its CLI takes `--repo --out --wpt --target --sdk --chrome --playwright --source`. Prepare a new output directory and source-bound preflight, and copy the saved frozen selection. `launcher.py` records those exact preparation and execution steps. It uses recorded local paths; adapt paths to a clean checkout of the exact source before replay. The controller builds all candidate artifacts and runs fresh Chrome plus all four candidates. Exact argv, working directories and environment identities are in `commands.json`, `controller-command.json`, `preflight-command.json` and `before-identity.json`.
