#!/usr/bin/env bash
# Build the native SDK from the exact source and patches in pins-158.json.
set -euo pipefail
exec 3>&1
exec 1>&2

source_dir=${1:?source checkout directory required}
target_dir=${2:?Cargo target directory required}
variant=${3:-default}
repo_root=$(cd "$(dirname "$0")/../../.." && pwd)
source_commit=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["source"]["commit"])' "$repo_root/crates/turbo-dom-v8/pins-158.json")

git clone https://github.com/denoland/rusty_v8.git "$source_dir"
git -C "$source_dir" checkout --detach "$source_commit"
git -C "$source_dir" submodule update --init --recursive
python3 "$repo_root/crates/turbo-dom-v8/scripts/prepare_158_native.py" --source "$source_dir"

features=()
if [[ "$variant" == simdutf ]]; then
  features=(--features simdutf)
elif [[ "$variant" != default ]]; then
  echo "unsupported V8 variant: $variant" >&2
  exit 2
fi
(
  cd "$source_dir"
  V8_FROM_SOURCE=1 NUM_JOBS="${NUM_JOBS:-1}" CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-1}" \
    CARGO_TARGET_DIR="$target_dir" cargo build --release "${features[@]}"
)

gn_out="$target_dir/release/gn_out"
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) library="$gn_out/obj/rusty_v8.lib" ;;
  *) library="$gn_out/obj/librusty_v8.a" ;;
esac
test -s "$library"
test -s "$gn_out/src_binding.rs"
python3 "$repo_root/crates/turbo-dom-v8/scripts/prepare_158_native.py" --source "$source_dir" --verify-only
python3 "$repo_root/crates/turbo-dom-v8/scripts/generate_158.py" --native-source "$source_dir" --check
printf 'RUSTY_V8_ARCHIVE=%s\n' "$library" >&3
printf 'RUSTY_V8_SRC_BINDING_PATH=%s\n' "$gn_out/src_binding.rs" >&3
printf 'RUSTY_V8_ARCHIVE_SHA256=%s\n' "$(shasum -a 256 "$library" | awk '{print $1}')" >&3
