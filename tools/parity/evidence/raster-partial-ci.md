# Manual raster gates and merged-region audit

The production raster and tiny-skia files in merged `a97e1fe3b2f019b23b641cb1c6abef63d1703a61`
match reviewed `720e695f69cb4527b62e2fa3454dc97cc3132328` byte-for-byte. The
raster differences preserve the newer component acceptance documentation,
composed-component example/context tests, and an equivalent `!is_empty()` test
assertion. There is no lost `RasterTarget` dispatch, culling, sampling, halo,
resource limit, logical-canvas receipt or legacy full-paint branch.

## Fast fresh validation

Push the reviewed integration commit, then request the manual partial mode:

```sh
gh workflow run ci.yml --ref <reviewed-integration-ref> \
  -f raster_only=true -f v8_arm64_only=false
```

This selects only `raster-partial`: three independent Ubuntu rows for default,
AVIF and JXL. Each row generates the pinned dependency *sources*, runs global
`RUSTFLAGS=-D warnings` with all-target Clippy and the complete native feature
tests, then actual LLVM tarpaulin with the unchanged 100% line floor. The AVIF
binary retains its existing 2400-second limit; default/JXL retain 600 seconds.
There is no V8 SDK build. Coverage JSON/stdout artifacts are retained even when a
row fails, so uncovered region lines can drive focused test additions.

The job name is explicitly PARTIAL. It is not complete release acceptance: it
omits browser-env/V8 platforms, layout, parser/addons, GPU/CoreText, MSRV and
other full-workflow gates. Both partial inputs together fail visibly before any
build. The existing ARM64-only manual selection still selects its V8 job alone.
PRs, ordinary manual runs and `workflow_call` retain all eleven original jobs;
`raster_only` is not an input accepted by `workflow_call`/publishing.

The local equivalents for each `FEATURES` value (`''`, `--features avif`, or
`--features jxl`) are:

```sh
python3 scripts/prepare-generated.py --download
RUSTFLAGS='-D warnings' cargo +1.98.0 clippy -p turbo-dom-raster --all-targets $FEATURES -- -D warnings
RUSTFLAGS='-D warnings' cargo +1.98.0 test -p turbo-dom-raster $FEATURES
RUSTFLAGS='-D warnings' cargo +1.98.0 tarpaulin --engine llvm -p turbo-dom-raster $FEATURES \
  --include-files 'crates/turbo-dom-raster/src/*' --timeout "$TIMEOUT" \
  --out Json --out Stdout --output-dir "coverage/$LABEL" --fail-under 100
```

Use Linux for the instrumented gates. Keep distinct feature receipts. Earlier
pre-region 100% coverage is not reusable for the added region implementation.
The prior 555 native tests plus added counter control, 11 legacy pixel hashes,
37 stock/sparse differentials and extracted-package proof are source-equivalent
semantic evidence; they do not replace fresh merged feature coverage.

The source self-tests evaluate the actual job predicates across PR,
workflow-call, normal/manual partial and conflicting-mode inputs, verify all
three feature rows/timeouts, retain the original normal gates, and require
strict/full-test/100% coverage commands. Run them with:

```sh
python3 -m unittest discover -s scripts -p 'test_ci_raster_selection.py'
```

No CI run, native build, codec test, coverage attempt or performance measurement
was launched while preparing this selection patch. The `region_paint` example
must be executed only in the separately coordinated timing window; it asserts
three repeated outputs exactly equal to the full-paint reference and reports
cold preparation/paint/copy work without claiming independent layout.
