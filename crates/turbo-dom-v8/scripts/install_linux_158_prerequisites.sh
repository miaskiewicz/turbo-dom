#!/usr/bin/env bash
# CI prerequisites for the source SDK; native tools never replace V8 source pins.
set -euo pipefail
sudo apt-get update
sudo apt-get install -y --no-install-recommends pkg-config libglib2.0-dev
if [[ "$(uname -m)" != aarch64 && "$(uname -m)" != arm64 ]]; then exit 0; fi
. /etc/os-release
if [[ "$ID" != ubuntu || "$VERSION_ID" != 24.04 ]]; then
  echo 'native ARM64 CI recipe requires Ubuntu 24.04' >&2
  exit 2
fi
sudo apt-get install -y --no-install-recommends ca-certificates curl gnupg
key=$(mktemp)
trap 'rm -f "$key"' EXIT
curl -fLsS https://apt.llvm.org/llvm-snapshot.gpg.key -o "$key"
fingerprint=$(gpg --show-keys --with-colons "$key" | awk -F: '$1 == "fpr" { print $10; exit }')
test "$fingerprint" = 6084F3CF814B57C1CF12EFD515CF4D18AF4F7421
gpg --dearmor < "$key" | sudo tee /usr/share/keyrings/turbo-v8-llvm.gpg >/dev/null
printf '%s\n' 'deb [signed-by=/usr/share/keyrings/turbo-v8-llvm.gpg] https://apt.llvm.org/noble/ llvm-toolchain-noble main' | sudo tee /etc/apt/sources.list.d/turbo-v8-llvm.list >/dev/null
sudo apt-get update
sudo apt-get install -y --no-install-recommends clang-24 libclang-24-dev python3-clang-24 libclang-rt-24-dev llvm-24 lld-24
# Chromium expects the target-triple path; Debian provides the same native file
# in lib/linux. Preserve that file and expose its expected toolchain location.
sudo mkdir -p /usr/lib/llvm-24/lib/clang/24/lib/aarch64-unknown-linux-gnu
builtins=/usr/lib/llvm-24/lib/clang/24/lib/aarch64-unknown-linux-gnu/libclang_rt.builtins.a
if [[ ! -e "$builtins" ]]; then
  sudo ln -s ../linux/libclang_rt.builtins-aarch64.a "$builtins"
fi
test -s "$builtins"
rustup toolchain install 1.99.0 --profile minimal --component rustfmt
native_root="${RUNNER_TEMP:?RUNNER_TEMP required}/turbo-v8-native-bindgen"
cargo install --locked --version 0.72.0 --root "$native_root" bindgen-cli --jobs 1
# Chromium passes this prefix-relative directory to bindgen explicitly.
ln -s /usr/lib/llvm-24/lib "$native_root/lib"
ln -s "$(rustup which --toolchain 1.99.0 rustfmt)" "$native_root/bin/rustfmt"
printf 'TURBO_V8_NATIVE_BINDGEN_ROOT=%s\n' "$native_root" >> "${GITHUB_ENV:?GITHUB_ENV required}"
