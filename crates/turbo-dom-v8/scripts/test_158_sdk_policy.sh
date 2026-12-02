#!/bin/bash
set -euo pipefail
base=$(cd "$(dirname "$0")/../../.." && pwd)
sdk=${1:?pass the verified SDK gn_out directory}
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$base/crates/turbo-dom-v8/.download/target-158-policy-tests"} CARGO_BUILD_JOBS=1
mkdir -p "$base/.evidence/chrome158"
export RUSTY_V8_ARCHIVE="$sdk/obj/librusty_v8.a" RUSTY_V8_ARCHIVE_SHA256=$(python3 -c 'import hashlib,sys; print(hashlib.file_digest(open(sys.argv[1], "rb"), "sha256").hexdigest())' "$sdk/obj/librusty_v8.a")
export RUSTY_V8_SRC_BINDING_PATH="$sdk/src_binding.rs" RUSTY_V8_SRC_BINDING_SHA256=$(python3 -c 'import hashlib,sys; print(hashlib.file_digest(open(sys.argv[1], "rb"), "sha256").hexdigest())' "$sdk/src_binding.rs")
cd "$base/crates/turbo-dom-v8/crate" || exit 1
log="$base/.evidence/chrome158"
if env -u RUSTY_V8_ARCHIVE -u RUSTY_V8_ARCHIVE_SHA256 -u RUSTY_V8_SRC_BINDING_PATH -u RUSTY_V8_SRC_BINDING_SHA256 cargo "+${CARGO_TOOLCHAIN:-stable}" check --lib -j 1 > "$log/policy-missing.log" 2>&1; then exit 11; fi
grep -Fq 'requires an explicit patched SDK' "$log/policy-missing.log" || exit 12
if RUSTY_V8_ARCHIVE_SHA256='' cargo "+${CARGO_TOOLCHAIN:-stable}" check --lib -j 1 > "$log/policy-empty.log" 2>&1; then exit 13; fi
grep -Fq 'requires an explicit patched SDK' "$log/policy-empty.log" || exit 14
if RUSTY_V8_SRC_BINDING_SHA256=0000000000000000000000000000000000000000000000000000000000000000 cargo "+${CARGO_TOOLCHAIN:-stable}" check --lib -j 1 > "$log/policy-bad-binding.log" 2>&1; then exit 15; fi
grep -Fq 'binding SHA-256 mismatch' "$log/policy-bad-binding.log" || exit 16
if RUSTY_V8_ARCHIVE_SHA256=0000000000000000000000000000000000000000000000000000000000000000 cargo "+${CARGO_TOOLCHAIN:-stable}" check --lib -j 1 > "$log/policy-bad-archive.log" 2>&1; then exit 17; fi
grep -Fq 'SHA-256 mismatch' "$log/policy-bad-archive.log" || exit 18
cargo "+${CARGO_TOOLCHAIN:-stable}" test --test timezone_override -j 1 > "$log/policy-valid-sdk.log" 2>&1 || exit 19
printf '%s\n' 'policy negative controls and valid SDK passed'
