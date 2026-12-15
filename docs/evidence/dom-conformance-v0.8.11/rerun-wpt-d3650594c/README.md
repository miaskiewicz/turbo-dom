# DOM WPT three-host rerun

Measured release commit `d3650594c` against WPT revision `e4262470e942d456c363f674c6b5eec749845aca` and Chrome for Testing 158.0.8127.88. All hosts used the same frozen selection of 401 variants, SHA-256 `2a3bf3127e6f7b9f613343575af7e1a3c84dcf49a84ec6f905dbd7c4712722c3`. The compressed reports and build provenance in this directory preserve the original outcomes. Generated inputs were fingerprinted, not regenerated for this run.

| Host | Complete | Timeout | Ordinary pass/fail | Provisional pass/fail |
| --- | ---: | ---: | ---: | ---: |
| Chrome | 401 | 0 | 46,729 / 319 | — |
| Rust browser-env | 400 | 1 | 1,880 / 35 | 44,673 / 285 |
| npm | 401 | 0 | 2,069 / 737 | 43,354 / 888 |

Provisional results use adapted hosts whose fidelity is not yet certified. Statuses are not all direct Chrome comparisons. The Rust timeout was `DOMTokenList-coverage-for-attributes`. The failure oracle also could not classify an empty-named `Event-isTrusted` failure; it is not counted as a pass.

Comparison with this run's Chrome control found 291 ordinary and 80 provisional Rust variants fully matching; 13 compared variants had local failures, 16 were uncomparable, and one timed out. npm had 151 ordinary and 74 provisional full matches, 97 ordinary and 56 provisional variants with failures, six adapter-confounded and 17 uncomparable.

Matching `(variant, subtest name)` observations in the same classification against the first run show Rust 72 ordinary and 70 provisional failures changed to passes, and npm 84 ordinary and 4,997 provisional failures changed to passes. No same-classification pass-to-fail changes were observed in that intersection. These are not total fixes: unmatched IDs, changed classifications and uncomparable variants are excluded. The first run remains separately recorded in `../final-wpt-7c1e278a9/`.
