#!/usr/bin/env bash
# Ubuntu 22.04 bindgen must not fall back to its old distro libclang.
set -euo pipefail
. /etc/os-release
[[ "$ID" == ubuntu && "$VERSION_ID" == 22.04 && "$(uname -m)" == x86_64 ]]
sudo apt-get install -y --no-install-recommends ca-certificates curl gnupg
key=$(mktemp)
trap 'rm -f "$key"' EXIT
curl -fLsS https://apt.llvm.org/llvm-snapshot.gpg.key -o "$key"
fingerprint=$(gpg --show-keys --with-colons "$key" | awk -F: '$1 == "fpr" { print $10; exit }')
test "$fingerprint" = 6084F3CF814B57C1CF12EFD515CF4D18AF4F7421
gpg --dearmor < "$key" | sudo tee /usr/share/keyrings/turbo-v8-llvm.gpg >/dev/null
printf '%s\n' 'deb [signed-by=/usr/share/keyrings/turbo-v8-llvm.gpg] https://apt.llvm.org/jammy/ llvm-toolchain-jammy-21 main' | sudo tee /etc/apt/sources.list.d/turbo-v8-llvm.list >/dev/null
sudo apt-get update
sudo apt-get install -y --no-install-recommends clang-21 libclang-21-dev
root="${RUNNER_TEMP:?RUNNER_TEMP required}/turbo-v8-x64-bindgen"
cargo install --locked --version 0.72.0 --root "$root" bindgen-cli --jobs "${CARGO_BUILD_JOBS:-1}"
resource=$(/usr/lib/llvm-21/bin/clang -print-resource-dir)
printf 'CLANG_PATH=/usr/lib/llvm-21/bin/clang\nLIBCLANG_PATH=/usr/lib/llvm-21/lib\nRUSTY_V8_BINDGEN_RESOURCE_DIR=%s\nTURBO_V8_X64_BINDGEN_ROOT=%s\n' "$resource" "$root" >> "${GITHUB_ENV:?GITHUB_ENV required}"
dpkg-query -W clang-21 libclang-21-dev
