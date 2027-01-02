# PR695: static text fit uses measured advances

Reviewed original contribution: `998fec937dcf493a60b864bcb9b414c02e2d490f`. Two independent adversarial reviews checked the change and its corrected tests. The release preserves the contributor history.

The static fit check now uses the same contextual advances as max-content measurement. An early empty-line return avoids walking the cursor for a line that cannot wrap. Native HTML behavior is unchanged. Tests keep actual text and glyphs, force a narrower wrap, and cover real floats, nested tables, edge reserve, cursor fallback and reset.

Actual matched tests: baseline 1pass/3fail; candidate4pass, same four tests and source inputs. Related checks:43inline units (including those four),57integration tests and5existing Chrome156 fixture tests pass. Six fresh pinned Chrome158 controls cover independent float/table/split-word geometry. Historical156 fixtures are not relabeled158. Strict all-target Layout Clippy and new Raster example Clippy pass. Rust/JS complexity limit9 passes. No new latency claim.

Changed production unit coverage is13/13mapped lines and4/4source branch arms. Only the four unit-test profiles are merged. The complete changed static block is in scope, with four unmapped comments explicit. Raw LLVM JSON/LCOV, source coordinates, file IDs, expansion IDs, profiles and source/binary hashes are retained. No coverage exclusions/floors or MC/DC claims.

The unchanged original WPT `css/css-sizing/clone-intrinsic-size.html` and reference are pinned to `e4262470e942d456c363f674c6b5eec749845aca`. Native/WASM parsers in Chrome/strict modes all serialize to the same pixels as the original input. Each serialized reference exactly preserves the original reference. The strict source/reference relation still FAILS23538/960000pixels on both baseline and candidate, with byte-identical source/ref PNGs and difference RGBA. This is an existing ordinary-block min-content gap under open #674, not a pass or new DOM test credit.

The reusable strict probe lives in `crates/turbo-dom-raster/examples/wpt_intrinsic_clone.rs`; its four-mode runner is `harness/dom-wpt/intrinsic-clone-run.mjs`. It writes all raw failures before exiting nonzero. Its separate diagnostic command does not add a known failing default Cargo test or hide a failure with an ignore, mask or tolerance. See the fixture README for exact commands.

`exact-proof.tar.gz` preserves actual checks and failures. Large native binaries and full images remain source-qualified in persistent `.evidence/release-0.8.12/pr695-review/`; artifact hashes are in the packet. Prior failed lint attempts and the pre-move strict reftest failures remain explicit.
