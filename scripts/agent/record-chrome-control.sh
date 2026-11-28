#!/usr/bin/env bash
# Run a control probe against the explicitly pinned current Stable Chrome.
#
# Only probes reviewed in chrome-oracle-probes.json are supported. They honor
# this contract; other historical probes may ignore arguments and overwrite
# their old fixtures:
#   node scripts/FOO-chrome-control.mjs [--chrome PATH] [--out FILE]
# with the executable and exact expected version set in the environment.
#
# This wrapper:
#   1. checks the probe was Biome-formatted and matches its reviewed source hash,
#   2. checks the selected Chrome binary's exact Stable version,
#   3. launches the probe with the locked `--use-mock-keychain --password-store=basic`
#      flags (the probe reads these from its own chromium.launch args; this wrapper
#      only sets the executable path),
#   4. writes only to an explicit versioned OUT, preserving historical controls.
#
# Usage: CHROME_EXECUTABLE=... scripts/agent/record-chrome-control.sh PROBE.mjs OUT.json
#   PROBE   a scripts/*-chrome-control.mjs file or short name (its basename
#           without the `-chrome-control.mjs` suffix).
#   OUT     required new output path (the historical default is never overwritten).
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
. "$HERE/lib.sh"

[ $# -eq 2 ] || { sed -n '1,/^set -euo/p' "$0" | sed '$d'; exit 1; }
probe="$1"; out="$2"

# Resolve the probe path.
case "$probe" in
  */*|*.mjs) ;;
  *) probe="scripts/${probe}-chrome-control.mjs" ;;
esac
probe="$(python3 -c 'import os,sys; print(os.path.realpath(os.path.join(sys.argv[1], sys.argv[2])))' "$REPO" "$probe")"
[ -f "$probe" ] || die "probe not found: $probe"
probe_rel="$(python3 -c 'import os,sys; print(os.path.relpath(sys.argv[2], os.path.realpath(sys.argv[1])))' "$REPO" "$probe")"
manifest="$HERE/chrome-oracle-probes.json"
probe_sha="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1])).get(sys.argv[2], ""))' "$manifest" "$probe_rel")"
[ -n "$probe_sha" ] || die "probe is not approved for explicit Chrome and output arguments: $probe_rel"

chrome="${CHROME_EXECUTABLE:-}"
[ -n "$chrome" ] || die "set CHROME_EXECUTABLE to the reviewed Stable Chrome binary"
need_path "CHROME_EXECUTABLE" "$chrome"
pin="$HERE/chrome-oracle-pin.json"
expected="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["version"])' "$pin")"
expected_sha="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["executable_sha256"])' "$pin")"
actual="$("$chrome" --version | sed 's/[[:space:]]*$//')"
[ "$actual" = "Google Chrome for Testing $expected" ] || die "expected Chrome for Testing $expected, got $actual"
actual_sha="$(shasum -a 256 "$chrome" | cut -d ' ' -f 1)"
[ "$actual_sha" = "$expected_sha" ] || die "selected Chrome executable differs from approved pin"
# Resolve before changing directory, and reject dangling symlinks too.
out="$(python3 -c 'import os,sys; print(os.path.abspath(sys.argv[1]))' "$out")"
[ ! -e "$out" ] && [ ! -L "$out" ] || die "refusing to overwrite existing control: $out"

cd "$REPO"

# Do not mutate source during recording. Format and review it before updating
# the allowlist; a missing or failing formatter must block recording.
biome="${BIOME_BIN:-$REPO/node_modules/.bin/biome}"
[ -x "$biome" ] || die "set BIOME_BIN to an installed Biome formatter"
"$biome" format "$probe" >/dev/null
actual_probe_sha="$(shasum -a 256 "$probe" | cut -d ' ' -f 1)"
[ "$actual_probe_sha" = "$probe_sha" ] || die "probe source differs from reviewed recording contract: $probe_rel"

args=(--chrome "$chrome" --out "$out")

set -x
exec node "$probe" "${args[@]}"
