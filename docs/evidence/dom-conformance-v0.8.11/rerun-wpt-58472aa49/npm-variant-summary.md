# npm frozen DOM WPT rerun

The npm host ran all 401 frozen variants at commit `58472aa49693b454fe9426f339bc5ae14bae9c8f`. The journal has a complete footer, with no unsupported, incomplete, timeout or harness-error variants. The frozen selection SHA-256 is `2a3bf3127e6f7b9f613343575af7e1a3c84dcf49a84ec6f905dbd7c4712722c3`. The paired browser is pinned Chrome 158.0.8127.88.

| Measure | d3650594c | 58472aa49 |
| --- | ---: | ---: |
| Frozen variants | 401 | 401 |
| Chrome-comparable variants | 384 | 386 |
| Comparable variants with zero npm subtest failures | 225 | 271 |
| All variants with zero npm subtest failures | 228 | 274 |
| Uncomparable variants | 17 | 15 |

A zero-failure variant is an execution count, not certified DOM parity. It includes provisional hosts. The comparable count excludes variants where the pinned Chrome result could not be compared. The 15 excluded variants and their Chrome nonpass counts are in the JSON. Each has a Chrome nonpass; none has duplicate test names. A Chrome nonpass does not itself establish a standards deviation.

For compared subtests, the new run records 260 direct failures, 123 classic-host, 75 Window-host, 49 virtual-clock and 2 synthetic-load provisional failures, plus one adapter-confounded failure. Other adapted outcomes stay provisional even when they pass. Of shared directly classified rows, 101 changed from fail to pass and one from pass to fail. The latter is strict indexed assignment on an existing HTMLCollection index. Some rows changed host classification, so the variant and failure count differences are not a count of independently verified fixes.

The npm report records clean tracked source and addon hashes. Its build provenance is a caller-supplied claim; it does not prove that the loaded binaries came from that source. The source reports and journal are archived as compressed files in this evidence directory and the prior rerun directory. Their uncompressed report hashes are pinned in the JSON. The npm journal SHA-256 is `c060b2e9c1fea330cd82424ed02ff4b05fd2b99b163f2e30816cec1acbcd977e`.

To regenerate the JSON from the archived reports, run:

```sh
node docs/evidence/dom-conformance-v0.8.11/rerun-wpt-58472aa49/npm-variant-summary.mjs \
  > npm-variant-summary.json
```

The generator also accepts five explicit paths in the order new npm, old npm, new comparison, old comparison and new Chrome. It checks each uncompressed SHA-256 and the frozen selection. The values are in `npm-variant-summary.json`. The source-backed deviation registry remains the authority for reviewed spec deviations; this summary adds none.
