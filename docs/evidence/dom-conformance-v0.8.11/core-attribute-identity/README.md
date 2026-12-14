# Direct core namespace attribute observations

These are direct Rust Tree API probes, not WPT runs. The new cases cover
namespaced value updates, Attr identity and name retention, removal and
re-creation, and empty namespace normalization. Chrome 158.0.8127.88 keeps
`p:flag` when an existing namespace/local-name pair is updated using `q:flag`.
Replacing the Attr node itself uses the new node and its name.

The 25 direct core actuals match pinned Chrome. The Rust probe was built from
the local checkout; executable SHA-256 was
`8ea16d3aaab0ece83e0bf6c3aada2c24c130d026ee3a22e1b2b9920a77d18099`.
This executable is not established as the final release build. The independent
browser control also covers lone-surrogate namespace and value code units.

- `native.json`: `2bc6b0fa23e092ace35f8a08c216faeac1cad531a53709d0a64576ea536697c8`
- `chrome.json`: `2390f27d1f4953f0be0588192d42e362611f3467426b6f5da1c04d2dda6d8810`
- `comparison.json`: `76fcfd0f79af61d8266c50d6832509a931b08f2ae76d36bbf81f969a84c8c1f0`
- `browser-control.js`: `3cabd156401a508f101c551b6f92eb75c0b9d947b92d968fbf2a9a50292b29a0`
- `browser-control.json`: `94a5a616e72be791c489e10e7809a557b6fbeffe76f994ab2f452b3850a2d739`

A narrow release-build benchmark alternated ten baseline and changed runs, each
performing 500,000 existing namespaced updates on one element. Median times
were 94.07 ms versus 94.24 ms for an 8-byte value, and 103.73 ms versus
105.66 ms for a 128-byte value. Sample ranges overlap; these noisy results do
not establish performance for other workloads.
