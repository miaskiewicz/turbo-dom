# Original intrinsic-clone diagnostic

One unchanged WPT reftest at revision
`e4262470e942d456c363f674c6b5eec749845aca`, with its exact reference and
upstream BSD license. `manifest.json` pins every source byte. No runtime resources
are needed. Four npm parser/profile combinations are delivery variants, not four
extra WPT tests or independent browser-layout proof.

The current raw result is **FAIL**: the static block-width model does not represent
the original `width:min-content` keyword. The matched pre-PR695 baseline and
candidate both differ by23538/960000 pixels and produce byte-identical source and
reference PNGs. All four serialized-reference fidelity checks match their original
reference with0 differing pixels. This is a pre-existing sizing gap tracked under
turbo-dom#674; PR695 does not fix it. No original assertion was replaced.

This is an explicit example probe, not a default Cargo test, ignored test or
expected-panic test. It retains the strict full-image RGBA relation and exits
nonzero on the gap after saving all raw outputs. No mask, tolerance or font
substitution is used. Static default bundled monospace and its actual font-byte
hash are recorded. Cross-renderer Chrome font/pixel parity is a separate question.

Build in the caller's existing target:

```sh
cargo +1.98.0 build --offline --locked -j2 -p turbo-dom-raster --example wpt_intrinsic_clone
PR695_WPT_OUT=/absolute/fresh/output target/debug/examples/wpt_intrinsic_clone
```

For all four genuine npm modes, pass the saved exact probe executable and its
SHA256 to the runner; its output directory must also be fresh:

```sh
node harness/dom-wpt/intrinsic-clone-run.mjs --raster-probe /absolute/saved/probe --raster-sha256 ACTUAL_SHA256 --out /absolute/fresh/four-mode-output
```

The runner records full exclusive-open child logs, snapshots and identity
receipts. `raster/report.json`, both PNGs, a full RGBA diff and every differing
coordinate are retained before the assertion fails. An exit1 with raw
`pass:false` remains a failed reftest; successful delivery/fidelity is not counted
as a WPT pass. Do not place this real CSS implementation gap in the DOM
current-standard expected-failure list.
