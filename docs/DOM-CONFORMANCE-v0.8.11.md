# Historical initial DOM conformance measurement

This ten-file snapshot is retained from source `4c7192d1a`; it is not the current
release work list or the later 401-variant measurement. See the
[active checklist](DOM-CONFORMANCE-CHECKLIST-v0.8.11.md) and
[release validation status](RELEASE-v0.8.11.md#validation). Original source IDs,
counts, limits and evidence links below remain unchanged.

This is a scoped measurement, not a claim of full DOM Standard conformance.
The reusable commands and adapter limits are in [the harness README](../harness/dom-wpt/README.md).
The DOM Standard points to [Web Platform Tests](https://dom.spec.whatwg.org/).

The measurement used WPT revision `e4262470e942d456c363f674c6b5eec749845aca`,
repository commit `4c7192d1a4625c97747082b62196afeeb8bcfdcc`, Node 26.11.0 and
Chrome for Testing 158.0.8127.88 on macOS arm64. The npm report records the
native addon hash. The browser-env and native-core reports record their probe
binary hashes; independent binary-to-source provenance is not established by
those hashes. The npm, browser-env and Chrome reports came from a clean source
checkout at the stated commit. The Chrome binary matched the repository pin.

| Surface | Scope | Result |
| --- | --- | --- |
| Chrome 158 | Ten reviewed traversal WPT files, 43 subtests | 43 pass |
| npm runtime | Same WPT identities | 20 pass, 21 fail, two adapter-confounded |
| Browser environment | Same WPT identities | 41 pass, two fail |
| Rust `Tree` core | Twelve separate spec-derived tree/attribute probes | 12 match Chrome |
| Rust `Tree` parser | Existing html5lib full-document suite | 1,591/1,591 pass; 200 fragment/script-on cases skipped |

The two npm cases labeled adapter-confounded compare TypeError constructors
across the adapter's Node VM and runtime realms. This label uses an error-message
heuristic and could also hide a product TypeError identity failure. They need a
same-realm control before the cause can be classified. Browser-env's two failing
subtests exercise `NodeIterator` retargeting when a filtered node or its ancestor
is removed. All WPT subtest sets and referenced script hashes matched Chrome.

The tracked WPT DOM tree contains 970 files. A file-name heuristic identifies
887 possible test files; it may count helper HTML as tests and is not the
upstream generated manifest. Ten reviewed files ran, and 877 possible tests
remain unreviewed and unsupported by these adapters. That is a file count, not
an official WPT test/variant denominator. Rust core has no JS test host, so WPT
execution is unsupported there; the Rust probes are not counted as WPT passes.

Raw reports, file and resource hashes, source state, errors and subtest names:
[npm](evidence/dom-conformance-v0.8.11/npm.json),
[Chrome](evidence/dom-conformance-v0.8.11/chrome.json),
[browser-env](evidence/dom-conformance-v0.8.11/browser-env.json),
[npm comparison](evidence/dom-conformance-v0.8.11/npm-comparison.json),
[browser-env comparison](evidence/dom-conformance-v0.8.11/browser-env-comparison.json),
[inventory](evidence/dom-conformance-v0.8.11/inventory.json) and
[native core](evidence/dom-conformance-v0.8.11/native-core.json).
