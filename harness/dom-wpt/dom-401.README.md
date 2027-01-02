# Reusable DOM release suite

Run this suite for each release. It selects **401 variants** from the pinned
**833 DOM testharness variants** (769 source files). The remaining 432 variants
are not selected or claimed as coverage. Grow a new reviewed suite when their
hosts and resource closures are ready; do not silently widen this release cap.

`selection.json` is the exact original source/URL list, including query variants.
`resources.json` holds the 455 source/helper hashes measured by the frozen
preflight. This closure includes reviewed preflight inputs, not just 401 source
files. Neither file contains expected PASS results. `suite.json` binds their
bytes and records extraction from the sealed 1b6451543 measurement. That old
archive is provenance only: no command needs docs or a previous result to run.
Tests, host guards, official manifest, strict expectations and oracle data live
under `harness/dom-wpt`; old release logs and one-off proof scripts stay in the
historical evidence archive and are not this suite's execution inputs.

## Get and check upstream tests

Use an independent WPT checkout. Do not copy upstream tests into docs or rewrite
the fixtures. Setup needs network access; the check and suite run use local files.

```sh
git clone https://github.com/web-platform-tests/wpt.git /path/to/wpt
git -C /path/to/wpt checkout --detach e4262470e942d456c363f674c6b5eec749845aca
npm run conformance:dom:check -- --wpt /path/to/wpt
```

The check rejects a wrong revision, tracked changes, altered/missing resources,
unknown source/URL pairs and changed license bytes. It runs no tests and gives no
host or conformance certification. Existing worker guards still check resource
closure and missing-resource behavior during actual execution.

## Run each release

Use a clean isolated source checkout and a new output directory outside it.
The existing controller builds the native parser, CSS, Promise/collection hosts
and four Rust probes, then runs fresh Chrome, npm Chrome mode, Rust Chrome mode,
npm strict mode and Rust strict mode on the same list. Each new release needs
new preflight, build receipts, journals and reports. Never reuse old receipts.
The current native build route is qualified on Node 26/macOS arm64; other hosts
need their own build and capability work, not a copied success receipt.

```sh
npm run conformance:dom:release -- --help
npm run conformance:dom:release -- \
  --repo /path/to/clean/turbo-dom --source FULL_COMMIT \
  --out /path/to/new-results --wpt /path/to/wpt \
  --target /path/to/isolated-cargo-target --sdk /path/to/verified-v8-sdk \
  --chrome /path/to/pinned-chrome --playwright /path/to/playwright-core \
  --node-prefix /path/to/node26 --node-gyp /path/to/node-gyp.js --prepare-only
```

Preparation only prints its plan; it creates no output directory and builds or
runs nothing. Save that stdout outside the intended results directory. Review
the plan and coordinate builds. Repeat with `--execute-all` in place of
`--prepare-only` to build and run, using an output path that still does not exist. The controller defaults to this
selection; an explicit `--frozen-selection` still must match the fixed 401 digest.
The controller validates the full reviewed preflight, then selects the exact frozen
401 pairs. New reviewed adapters stay outside this suite; `selection-scope.json`
records their count. A missing or unready frozen pair still stops the run.

Run it under a process-scoped sleep inhibitor on hosts that can sleep. Do not
raise worker budgets to hide a failure. Raw WPT FAIL rows, strict expected FAIL
rows, provisional hosts and qualified uncomparable pairs stay separate. A
completed run is not an all-host certification. See the [main runbook](../../README.md).
`npm run conformance` is the separate HTML parser suite, not this DOM battery.

## WPT license

Upstream: [web-platform-tests](https://github.com/web-platform-tests/wpt), revision
`e4262470e942d456c363f674c6b5eec749845aca`. [WPT-LICENSE.md](WPT-LICENSE.md)
is the byte-exact upstream BSD 3-Clause notice. Individual upstream files retain
their own notices in the external checkout. These notices and the pinned revision
must stay with any future vendored fixture distribution. The official manifest
and these inventories retain their upstream attribution; no fixture text is
relicensed by this suite.
