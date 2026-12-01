# HTML scene decoded-resource transfer

Review target: `6490642f0882fbe0fce113e9c36b1f398d5edea3`; release diff base:
`aade346fc2ee146bbbf5f8ff15c46d03d4d13521`.

`PreparedPaintScene::from_html` decoded assets into an owned map, then passed
`decoded.clone()` into capture while the original remained borrowed by the
intrinsic-size resolver. `DecodedImage::rgba` is a `Vec<u8>`: this duplicates all
decoded pixel bytes and keeps both buffers alive during layout. The original
map is discarded after the call.

The shared layout step now returns its owned `LayoutSnapshot` separately. After
the resolver borrow ends, HTML capture moves the original decoded map into the
same validated scene constructor. Direct styled capture still uses that shared
layout step and consumes its provided resources as before. Image validation
still follows layout; mask-option rejection still precedes decoding. No cache,
image-selection policy, decoder, layout arithmetic or resource budget changed.

Causal test:

```
cargo test --locked --offline -j1 -p turbo-dom-raster --lib \
  html_capture_transfers_decoded_pixel_storage_without_copying -- --test-threads=1
```

A test-only thread-local observer records decoded vector address and byte count
immediately after resource parsing. A 73×59 RGBA fixture has 17,228 decoded bytes.
On the original production source, retained storage has a different address;
the assertion fails, observing all 17,228 bytes duplicated. On the fix, the
retained vector has the original address, proving ownership transfer without
that pixel-buffer copy. Both source and clone are live when the original code
clones them, so allocator reuse cannot make the pointer comparison ambiguous.

The same test checks all 5,200 output pixels of the selected image on an 80×65
transparent canvas, exact decoded bytes, resource lifetime after dropping raw
input, and exactly one layout capture. An unsupported mask request is rejected
before the resource observer is reached. The original source passes those
output/lifetime/error checks and fails only the storage-copy assertion.

Validation logs are retained at `/private/tmp/088-perf-raster-{final-red,suite,final-green,clippy}.log`.
The broader default library, prepared-screenshot and scene-work checks exercise
selection, snapshots, clipping, resource ownership and operation counters. No
elapsed-time improvement, total peak-RSS reduction, optional decoder acceptance
or new whole-crate coverage result is claimed by this review.

Observed checks: default library 336/336, prepared screenshots 6/6, scene work
8/8; final focused storage test 1/1 and final scene work 8/8; strict all-target
Clippy, changed-file rustfmt and CC9 pass. A separate preceding test-only commit
replaces an inherited nonempty-slice assertion with the equivalent typed
`assert_ne!`, as required by the observed Rust 1.99 Clippy diagnostic; its
membership predicate is unchanged. The final focused test uses direct address
identity, avoiding an artificial unexecuted copy-error branch in green coverage.
