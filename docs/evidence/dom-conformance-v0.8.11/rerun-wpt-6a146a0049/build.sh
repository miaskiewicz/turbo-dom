#!/bin/bash
set -euo pipefail
cd /Users/grzegorz/github-flux/turbo-dom
OUT=/private/tmp/dom-full-6a146a0049
SDK="$PWD/.evidence/release-0.8.10-parity-session-2026-12-08/dependencies/turbo-test-0810-sdk"
export CARGO_TARGET_DIR=/private/tmp/turbo-dom-wpt-target CARGO_NET_OFFLINE=true
export RUSTY_V8_ARCHIVE="$SDK/librusty_v8.a" RUSTY_V8_SRC_BINDING_PATH="$SDK/src_binding.rs"
export RUSTY_V8_ARCHIVE_SHA256=c0fb08bd40b347ae58583c420193c9a1ef990221c58592d53b796fd2584d1665
export RUSTY_V8_SRC_BINDING_SHA256=d9bd6f77bfcfc6910c68c13c6894b55c4f11773888a4fd786045a6de1fa055c0
cp index.js "$OUT/artifacts/index.js.before"
cp index.d.ts "$OUT/artifacts/index.d.ts.before"
restore() { cp "$OUT/artifacts/index.js.before" index.js; cp "$OUT/artifacts/index.d.ts.before" index.d.ts; }
trap restore EXIT
python3 "$OUT/identity.py" before
cargo metadata --offline --locked --format-version 1 --config 'patch.crates-io.turbo-dom-v8.path="/private/tmp/turbo-popup-v8"' > "$OUT/cargo-metadata.json"
cargo build --offline --locked --config 'patch.crates-io.turbo-dom-v8.path="/private/tmp/turbo-popup-v8"' -p turbo-dom-browser-env --features host-internals --example parity_probe --example wpt_document_probe --example wpt_async_probe --example wpt_classic_probe > "$OUT/logs/native.log" 2>&1
cp "$CARGO_TARGET_DIR/debug/examples/"{parity_probe,wpt_document_probe,wpt_async_probe,wpt_classic_probe} "$OUT/artifacts/"
cargo build --offline --locked -p turbo-dom --example dom_native_conformance > "$OUT/logs/core.log" 2>&1
cp "$CARGO_TARGET_DIR/debug/examples/dom_native_conformance" "$OUT/artifacts/"
./node_modules/.bin/napi build --platform > "$OUT/logs/parser.log" 2>&1
cp turbo-dom-parser.darwin-arm64.node "$OUT/artifacts/"
cp index.js "$OUT/artifacts/index.js.generated"
cp index.d.ts "$OUT/artifacts/index.d.ts.generated"
restore
cargo build --offline --locked --release --no-default-features --features napi-bind,css-backend --target aarch64-apple-darwin > "$OUT/logs/css.log" 2>&1
cp "$CARGO_TARGET_DIR/aarch64-apple-darwin/release/libturbo_dom_parser.dylib" native-css/turbo-dom-css.darwin-arm64.node
cp native-css/turbo-dom-css.darwin-arm64.node "$OUT/artifacts/"
python3 "$OUT/identity.py" after
