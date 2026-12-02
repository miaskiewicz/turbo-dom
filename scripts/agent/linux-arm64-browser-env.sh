#!/usr/bin/env bash
# Snapshot selected tracked edits, then run one isolated Linux arm64 gate.
set -euo pipefail
repo=$(cd "$(dirname "$0")/../.." && pwd)
mode=focused
resume=
filter=node_type
filter_set=0
paths=()
usage() {
  printf '%s\n' 'Usage: linux-arm64-browser-env.sh [--mode prepare|focused|full] [--filter TEST_FILTER] [--resume RUN_DIR] [-- PATH ...]'
  printf '%s\n' 'Default paths are browser_env.rs and perf_gates_tests.rs; see LINUX-ARM64-BROWSER-ENV.md.'
}
while (($#)); do
  case "$1" in
    --help|-h) usage; exit 0 ;;
    --mode) mode=${2:?missing mode}; shift 2 ;;
    --filter) ((filter_set == 0)) || { echo 'filter specified more than once' >&2; exit 2; }; filter=${2:?missing filter}; filter_set=1; shift 2 ;;
    --resume) resume=${2:?missing run directory}; shift 2 ;;
    --) shift; paths=("$@"); break ;;
    *) usage >&2; exit 2 ;;
  esac
done
case "$mode" in prepare|focused|full) ;; *) usage >&2; exit 2 ;; esac
if ((filter_set)); then
  [[ "$mode" == focused ]] || { echo '--filter requires focused mode' >&2; exit 2; }
fi
[[ ${#filter} -le 128 && "$filter" =~ ^[A-Za-z0-9_][A-Za-z0-9_:.-]*$ ]] || {
  echo 'filter must be a nonempty test name of at most 128 ASCII letters, digits, _, :, . or -' >&2
  exit 2
}
cd "$repo"
tools=${LINUX_V8_TOOLS_DIR:-$repo/crates/turbo-dom-v8/.download/linux-arm64-tools}
cache=${LINUX_V8_CACHE_DIR:-$repo/crates/turbo-dom-v8/.download/linux-arm64-cargo-home}
source_archive=${V8_SOURCE_ARCHIVE:-$repo/crates/turbo-dom-v8/.download/rusty_v8-158-source.tar.gz}
reference=${LINUX_V8_REFERENCE_CONTAINER:-turbo-v8-158-linux-arm64-browser-env}

source_manifest() {
  python3 - "$1" <<'PY'
import hashlib, json, os, pathlib, sys
root = pathlib.Path(sys.argv[1])
result = {}
for directory, dirs, files in os.walk(root, followlinks=False):
    dirs.sort()
    files.sort()
    for name in dirs + files:
        p = pathlib.Path(directory) / name
        key = p.relative_to(root).as_posix()
        if p.is_symlink():
            result[key] = {"symlink": os.readlink(p)}
        elif p.is_file():
            result[key] = {"sha256": hashlib.file_digest(p.open("rb"), "sha256").hexdigest(),
                           "executable": bool(p.stat().st_mode & 0o111)}
print(json.dumps(result, sort_keys=True, indent=2))
PY
}

verify_sdk() {
  python3 - "$run/source/crates/turbo-dom-v8/pins-158.json" "$tools" <<'PY'
import hashlib, json, pathlib, sys
pins = json.loads(pathlib.Path(sys.argv[1]).read_text())["sdk_linux_arm64"]
root = pathlib.Path(sys.argv[2]) / "cargo-target/release/gn_out"
paths = {"archive": (root / "obj/librusty_v8.a", pins["archive_sha256"]),
         "binding": (root / "src_binding.rs", pins["src_binding_sha256"])}
record = {}
for name, (path, expected) in paths.items():
    with path.open("rb") as f:
        actual = hashlib.file_digest(f, "sha256").hexdigest()
    if actual != expected:
        raise SystemExit(f"{name} hash differs: {actual} != {expected}")
    record[name] = {"path": str(path), "sha256": actual}
print(json.dumps(record, sort_keys=True, indent=2))
PY
}

if [[ -n "$resume" ]]; then
  [[ "$mode" != prepare ]] || { echo 'prepare requires a new snapshot' >&2; exit 2; }
  ((${#paths[@]} == 0)) || { echo 'paths cannot be changed when resuming a snapshot' >&2; exit 2; }
  run=$(cd "$resume" && pwd)
  [[ -f "$run/source-manifest.json" && -f "$run/image-id.txt" ]] || { echo 'invalid run directory' >&2; exit 2; }
  tools=$(cat "$run/tools-path.txt")
  image=$(cat "$run/image-id.txt")
else
  if ((${#paths[@]} == 0)); then
    paths=(crates/turbo-dom-browser-env/src/browser_env.rs crates/turbo-dom-browser-env/src/perf_gates_tests.rs)
  fi
  for path in "${paths[@]}"; do
    [[ "$path" != /* && "$path" != *..* ]] || { echo "invalid source path: $path" >&2; exit 2; }
    git ls-files --error-unmatch -- "$path" >/dev/null
  done
  if [[ -n "${LINUX_V8_IMAGE_ID:-}" ]]; then
    image=$LINUX_V8_IMAGE_ID
  else
    image=$(docker inspect --format '{{.Image}}' "$reference")
  fi
  docker image inspect "$image" >/dev/null
  mkdir -p "$repo/.evidence/chrome158"
  run=$(mktemp -d "$repo/.evidence/chrome158/linux-arm64-browser-env.XXXXXXXX")
  date -u '+%Y-%m-%dT%H:%M:%SZ' > "$run/created-at-utc.txt"
  commit=$(git rev-parse HEAD)
  printf '%s\n' "$commit" > "$run/source-commit.txt"
  printf '%s\n' "${paths[@]}" > "$run/source-paths.txt"
  printf '%s\n' "$image" > "$run/image-id.txt"
  printf '%s\n' "$tools" > "$run/tools-path.txt"
  git status --short > "$run/worktree-status.txt"
  git diff --binary "$commit" -- "${paths[@]}" > "$run/candidate.patch"
  mkdir "$run/source"
  git archive "$commit" | tar -x -C "$run/source"
  if [[ -s "$run/candidate.patch" ]]; then
    git_dir=$(git rev-parse --absolute-git-dir)
    git --git-dir="$git_dir" --work-tree="$run/source" -C "$run/source" apply --check "$run/candidate.patch"
    git --git-dir="$git_dir" --work-tree="$run/source" -C "$run/source" apply "$run/candidate.patch"
  fi
  cp -cR "$repo/crates/turbo-dom-v8/crate" "$run/source/crates/turbo-dom-v8/crate"
  python3 "$run/source/crates/turbo-dom-v8/scripts/generate_158.py" --archive "$source_archive" --output "$run/source/crates/turbo-dom-v8/crate" --check > "$run/generator-check.log"
  cp -cR "$repo/crates/turbo-dom-tiny-skia/crate" "$run/source/crates/turbo-dom-tiny-skia/crate"
  python3 "$run/source/crates/turbo-dom-tiny-skia/scripts/generate.py" --output "$run/source/crates/turbo-dom-tiny-skia/crate" --check > "$run/tiny-skia-generator-check.log"
  source_manifest "$run/source" > "$run/source-manifest.json"
  shasum -a 256 "$run/candidate.patch" "$source_archive" > "$run/source-inputs.sha256"
  cp -cR "$tools/browser-env-target" "$run/target"
  cp -cR "$cache" "$run/cache"
fi

if [[ "$mode" == prepare ]]; then
  verify_sdk > "$run/sdk-before-prepare.json"
  printf 'Prepared evidence directory: %s\n' "$run"
  exit 0
fi

[[ ! -e "$run/$mode.log" && ! -e "$run/$mode-container.txt" ]] || { echo "mode $mode already attempted in $run" >&2; exit 2; }
source_manifest "$run/source" > "$run/source-manifest-$mode.json"
cmp "$run/source-manifest.json" "$run/source-manifest-$mode.json"
verify_sdk > "$run/sdk-before-$mode.json"
platform=$(docker image inspect --format '{{.Os}}/{{.Architecture}}' "$image")
[[ "$platform" == linux/arm64 ]] || { echo "image platform is $platform, expected linux/arm64" >&2; exit 1; }
printf '%s\n' "$platform" > "$run/$mode-image-platform.txt"
archive_hash=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["archive"]["sha256"])' "$run/sdk-before-$mode.json")
binding_hash=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["binding"]["sha256"])' "$run/sdk-before-$mode.json")
name="$(basename "$run")-$mode"
printf '%s\n' "$name" > "$run/$mode-container.txt"
features=host-internals,test-support
if [[ "$mode" == focused ]]; then
  printf '%s\n' "$filter" > "$run/focused-filter.txt"
  test_command="cargo test --offline --locked -p turbo-dom-browser-env --lib --features host-internals,test-support -j 1 $filter -- --test-threads=1"
else
  test_command='cargo test --offline --locked -p turbo-dom-browser-env --lib --features host-internals,test-support -j 1 -- --test-threads=1'
fi
common=(--name "$name" --network none --cpus=1 --mount "type=bind,src=$run/source,dst=/work,readonly" --mount "type=bind,src=$tools,dst=/tools,readonly" --mount "type=bind,src=$run/target,dst=/tools/browser-env-target" --mount "type=bind,src=$run/cache,dst=/cache" -e CARGO_HOME=/cache -e CARGO_TARGET_DIR=/tools/browser-env-target -e CARGO_BUILD_JOBS=1 -e RUSTUP_TOOLCHAIN=1.99.0 -e LIBCLANG_PATH=/usr/lib/llvm-24/lib -e RUSTY_V8_ARCHIVE=/tools/cargo-target/release/gn_out/obj/librusty_v8.a -e "RUSTY_V8_ARCHIVE_SHA256=$archive_hash" -e RUSTY_V8_SRC_BINDING_PATH=/tools/cargo-target/release/gn_out/src_binding.rs -e "RUSTY_V8_SRC_BINDING_SHA256=$binding_hash" --entrypoint /bin/sh "$image")
command="export PATH=/usr/local/rustup/toolchains/1.99.0-aarch64-unknown-linux-gnu/bin:\$PATH; cd /work; $test_command"
printf '%q ' docker run "${common[@]}" -c "$command" > "$run/$mode-command.sh"
printf '\n' >> "$run/$mode-command.sh"
date -u '+%Y-%m-%dT%H:%M:%SZ' > "$run/$mode-started-at-utc.txt"
printf 'Evidence directory: %s\nContainer: %s\n' "$run" "$name"
set +e
docker run "${common[@]}" -c "$command" 2>&1 | tee "$run/$mode.log"
pipe_codes=("${PIPESTATUS[@]}")
result=${pipe_codes[0]}
log_result=${pipe_codes[1]}
set -e
printf '%s\n' "$result" > "$run/$mode-exit-code.txt"
printf '%s\n' "$log_result" > "$run/$mode-log-exit-code.txt"
date -u '+%Y-%m-%dT%H:%M:%SZ' > "$run/$mode-finished-at-utc.txt"
docker inspect --format '{{.State.Status}} {{.State.ExitCode}}' "$name" > "$run/$mode-container-state.txt" 2>&1 || true
verify_sdk > "$run/sdk-after-$mode.json"
source_manifest "$run/source" > "$run/source-manifest-after-$mode.json"
cmp "$run/source-manifest.json" "$run/source-manifest-after-$mode.json"
shasum -a 256 "$run/$mode.log" "$run/$mode-command.sh" "$run/sdk-before-$mode.json" "$run/sdk-after-$mode.json" > "$run/$mode-receipt.sha256"
if ((result)); then exit "$result"; fi
if ((log_result)); then exit "$log_result"; fi
if [[ "$mode" == focused ]]; then
  if ! grep -Eq '^running [1-9][0-9]* tests?$' "$run/$mode.log"; then
    printf '%s\n' 'no tests or test count missing' > "$run/focused-filter-match.txt"
    echo 'focused filter matched no tests (or test count was missing)' >&2
    exit 1
  fi
  printf '%s\n' 'matched' > "$run/focused-filter-match.txt"
fi
printf 'Gate %s passed. Evidence: %s\n' "$mode" "$run"
