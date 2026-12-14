# Direct core namespace attribute observations

These are direct Rust Tree API probes, not WPT runs. The new cases cover
namespaced value updates, Attr identity and name retention, removal and
re-creation, and empty namespace normalization. Chrome 158.0.8127.88 keeps
`p:flag` when an existing namespace/local-name pair is updated using `q:flag`.
Replacing the Attr node itself uses the new node and its name.

The 43 direct core actuals match pinned Chrome. The Rust probe was built at
commit `b7e5e21f24286642b1b65f9eb01eb4217be78993`, with tracked files clean
and one untracked handoff file (`INITEVENT-AUDIT-HANDOFF.local.md`). Ignored
build artifacts were not inventoried. The command was:

```sh
source /private/tmp/turbo-surf-v0810-sdk/env.sh
CARGO_TARGET_DIR=/private/tmp/turbo-dom-core-characterdata-target cargo run --offline -p turbo-dom --example dom_native_conformance
```

The executable SHA-256 was
`67fcfca0f3ed678e089615afb61cbd8457b52220579b2edc820cb9ea34087151`.
This executable is not established as the final release build. The independent
browser control also covers lone-surrogate namespace and value code units.

- `native.json`: `d29d4853e798935b296134b3321124dc21cd9cbb8d0ca949b8a1b8a9f569e183`
- `chrome.json`: `89f7ba624620871f6a17642a1d8c3734589209669b494ef3703a37ef3de269bc`
- `comparison.json`: `3041127f6407fdb6df3110f41fdd8883c56db7d70d9b7ece642a553d68a93bdd`
- `browser-control.js`: `3cabd156401a508f101c551b6f92eb75c0b9d947b92d968fbf2a9a50292b29a0`
- `browser-control.json`: `94a5a616e72be791c489e10e7809a557b6fbeffe76f994ab2f452b3850a2d739`

A narrow release-build benchmark alternated ten baseline and changed runs, each
performing 500,000 existing namespaced updates on one element. Median times
were 94.07 ms versus 94.24 ms for an 8-byte value, and 103.73 ms versus
105.66 ms for a 128-byte value. Sample ranges overlap; these noisy results do
not establish performance for other workloads.
