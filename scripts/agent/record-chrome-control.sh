#!/usr/bin/env bash
# Run a control probe against the explicitly pinned current Stable Chrome.
#
# All in-repo controls live at scripts/*-chrome-control.mjs and share the same
# contract:
#   node scripts/FOO-chrome-control.mjs [--chrome PATH] [--out FILE]
# with the executable and exact expected version set in the environment.
#
# This wrapper:
#   1. biome-formats the probe first (CI's lint runs on repo files too, so a
#      hand-edited probe needs formatting before the commit lands),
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
[ -f "$REPO/$probe" ] || die "probe not found: $probe"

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
[ ! -e "$out" ] || die "refusing to overwrite existing control: $out"

cd "$REPO"

# Biome-format the probe first. A missing or failing formatter must block a
# recording, otherwise its documented source hash may describe unreviewed text.
biome="${BIOME_BIN:-$REPO/node_modules/.bin/biome}"
[ -x "$biome" ] || die "set BIOME_BIN to an installed Biome formatter"
"$biome" format --write "$probe" >/dev/null

args=(--chrome "$chrome" --out "$out")

set -x
exec node "$probe" "${args[@]}"
