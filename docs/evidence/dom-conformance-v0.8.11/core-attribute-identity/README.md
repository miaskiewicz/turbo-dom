# Direct core namespace attribute observations

These are direct Rust Tree API probes, not WPT runs. The new cases cover
namespaced value updates, Attr identity and name retention, removal and
re-creation, and empty namespace normalization. Chrome 158.0.8127.88 keeps
`p:flag` when an existing namespace/local-name pair is updated using `q:flag`.
Replacing the Attr node itself uses the new node and its name.

The 33 direct core actuals match pinned Chrome. The Rust probe was built from
the local checkout; executable SHA-256 was
`f505035910719c80841dd410d2ebd6386de04917dc0dd7ffe9f40d87ae1d0c62`.
This executable is not established as the final release build. The independent
browser control also covers lone-surrogate namespace and value code units.

- `native.json`: `9ae544a23263d31d10e540b3fc6ab0c4448b11e72e87d870f7a9eea1160412b9`
- `chrome.json`: `d7203c0752ee7267e9aae5495682752b8e99bba88a5e8357d70f318a771f9353`
- `comparison.json`: `7ff8949e95c507a33fc5c9ad0d37a49b3c663919f2b2893651055c096b42ccd2`
- `browser-control.js`: `3cabd156401a508f101c551b6f92eb75c0b9d947b92d968fbf2a9a50292b29a0`
- `browser-control.json`: `94a5a616e72be791c489e10e7809a557b6fbeffe76f994ab2f452b3850a2d739`

A narrow release-build benchmark alternated ten baseline and changed runs, each
performing 500,000 existing namespaced updates on one element. Median times
were 94.07 ms versus 94.24 ms for an 8-byte value, and 103.73 ms versus
105.66 ms for a 128-byte value. Sample ranges overlap; these noisy results do
not establish performance for other workloads.
