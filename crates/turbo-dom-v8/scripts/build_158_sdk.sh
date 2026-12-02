#!/usr/bin/env bash
# Build the native SDK from the exact source and patches in pins-158.json.
set -euo pipefail
exec 3>&1
exec 1>&2

source_dir=${1:?source checkout directory required}
target_dir=${2:?Cargo target directory required}
variant=${3:-default}
repo_root=$(cd "$(dirname "$0")/../../.." && pwd)
if command -v python3 >/dev/null 2>&1; then python_cmd=python3; else python_cmd=python; fi
source_commit=$("$python_cmd" -c 'import json,sys; print(json.load(open(sys.argv[1]))["source"]["commit"])' "$repo_root/crates/turbo-dom-v8/pins-158.json")

if ! command -v python >/dev/null 2>&1; then
  # Chromium's GN metagen invokes python even on hosts that only ship python3.
  python_shim=$(mktemp -d "${TMPDIR:-/tmp}/turbo-v8-python.XXXXXXXX")
  trap 'rm -rf "$python_shim"' EXIT
  ln -s "$(command -v python3)" "$python_shim/python"
  export PATH="$python_shim:$PATH"
fi

git -c core.symlinks=true clone --config core.symlinks=true https://github.com/denoland/rusty_v8.git "$source_dir"
git -C "$source_dir" checkout --detach "$source_commit"
git -c core.symlinks=true -C "$source_dir" submodule update --init --recursive
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*)
    "$python_cmd" "$repo_root/crates/turbo-dom-v8/scripts/native_windows_158.py" --source "$source_dir"
    ;;
esac
"$python_cmd" "$repo_root/crates/turbo-dom-v8/scripts/prepare_158_native.py" --source "$source_dir"

if [[ "$(uname -s)" == Linux ]]; then
  pkg-config --exists glib-2.0 gmodule-2.0 gobject-2.0 gthread-2.0
  if [[ "$(uname -m)" == x86_64 ]]; then
    "$python_cmd" "$repo_root/crates/turbo-dom-v8/scripts/native_linux_x64_bindgen_158.py" \
      --source "$source_dir" --bindgen-root "${TURBO_V8_X64_BINDGEN_ROOT:?install the x64 bindgen prerequisites first}" \
      --llvm-root /usr/lib/llvm-21 --receipt "$target_dir/native-toolchain-158.json" >&2
  fi
  if [[ "$(uname -m)" == aarch64 || "$(uname -m)" == arm64 ]]; then
    # Preserve the caller's Cargo compiler when cd enters upstream's checkout
    # (whose rust-toolchain.toml otherwise silently selects Rust 1.91).
    export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-$(rustup show active-toolchain | cut -d ' ' -f 1)}"
    export CLANG_BASE_PATH=/usr/lib/llvm-24
    export LIBCLANG_PATH="$CLANG_BASE_PATH/lib"
    # Cargo bindgen must discover headers with the same native Clang as GN,
    # rather than an unrelated host/PATH compiler or libclang default resource.
    export CLANG_PATH="$CLANG_BASE_PATH/bin/clang"
    export RUSTY_V8_BINDGEN_RESOURCE_DIR="$("$CLANG_PATH" -print-resource-dir)"
    export RUSTC_BOOTSTRAP=1
    native_args=$("$python_cmd" "$repo_root/crates/turbo-dom-v8/scripts/native_linux_158.py" \
      --source "$source_dir" --bindgen-root "${TURBO_V8_NATIVE_BINDGEN_ROOT:?native ARM64 bindgen root required}" \
      --receipt "$target_dir/native-toolchain-158.json")
    export GN_ARGS="${GN_ARGS:-} $native_args"
  fi
fi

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
"$python_cmd" "$repo_root/crates/turbo-dom-v8/scripts/prepare_158_native.py" --source "$source_dir" --verify-only
"$python_cmd" "$repo_root/crates/turbo-dom-v8/scripts/generate_158.py" --native-source "$source_dir" --check
printf 'RUSTY_V8_ARCHIVE=%s\n' "$library" >&3
printf 'RUSTY_V8_SRC_BINDING_PATH=%s\n' "$gn_out/src_binding.rs" >&3
printf 'RUSTY_V8_ARCHIVE_SHA256=%s\n' "$("$python_cmd" -c 'import hashlib,sys; print(hashlib.file_digest(open(sys.argv[1], "rb"), "sha256").hexdigest())' "$library")" >&3
printf 'RUSTY_V8_SRC_BINDING_SHA256=%s\n' "$("$python_cmd" -c 'import hashlib,sys; print(hashlib.file_digest(open(sys.argv[1], "rb"), "sha256").hexdigest())' "$gn_out/src_binding.rs")" >&3
