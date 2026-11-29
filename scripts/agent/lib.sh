#!/usr/bin/env bash
# Shared helpers for scripts/agent/*.
# Source, don't exec: `. "$(dirname "$0")/lib.sh"`.
#
# Exports:
#   REPO           absolute repo root (the dir with package.json)
#   CACHE_ROOT     ~/.cache/turbo-consolidation
#   CHROME156      Chrome for Testing 156 headless-shell binary (macOS arm64 cache)
#   V8_ARCHIVE     explicit patched Chrome 158 SDK archive; no legacy default
#   TARGET_DIR     worktree-local CARGO_TARGET_DIR
#   RUSTY_V8_ARCHIVE / CARGO_TARGET_DIR  passed to child processes
#
# Also prints, when run as a script with --help, a one-line probe of each path.
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
CACHE_ROOT="${CACHE_ROOT:-$HOME/.cache/turbo-consolidation}"
CHROME156="${CHROME156:-$CACHE_ROOT/chrome156/chrome-headless-shell-mac-arm64/chrome-headless-shell}"
V8_ARCHIVE="${RUSTY_V8_ARCHIVE:-${V8_ARCHIVE:-}}"
TARGET_DIR="${TARGET_DIR:-$REPO/crates/turbo-dom-v8/.download/target-agent-158}"

[ -z "$V8_ARCHIVE" ] || export RUSTY_V8_ARCHIVE="$V8_ARCHIVE"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$TARGET_DIR}"

# die MESSAGE — print to stderr and exit non-zero.
die() { printf '%s\n' "$*" >&2; exit 1; }

# need_path LABEL PATH — fail if PATH does not exist.
need_path() { [ -e "$2" ] || die "missing $1: $2"; }

# Verify both files before invoking Cargo; a path alone is not SDK provenance.
require_158_sdk() {
  local binding="${RUSTY_V8_SRC_BINDING_PATH:-}"
  local archive_sha="${RUSTY_V8_ARCHIVE_SHA256:-}"
  local binding_sha="${RUSTY_V8_SRC_BINDING_SHA256:-}"
  [ -n "$V8_ARCHIVE" ] || die "set RUSTY_V8_ARCHIVE to the patched Chrome 158 SDK"
  [ -n "$binding" ] || die "set RUSTY_V8_SRC_BINDING_PATH to its matching binding"
  need_path "RUSTY_V8_ARCHIVE" "$V8_ARCHIVE"
  need_path "RUSTY_V8_SRC_BINDING_PATH" "$binding"
  [[ "$archive_sha" =~ ^[[:xdigit:]]{64}$ ]] || die "set a valid RUSTY_V8_ARCHIVE_SHA256"
  [[ "$binding_sha" =~ ^[[:xdigit:]]{64}$ ]] || die "set a valid RUSTY_V8_SRC_BINDING_SHA256"
  python3 - "$V8_ARCHIVE" "$archive_sha" "$binding" "$binding_sha" <<'PY'
import hashlib, sys
for path, expected in ((sys.argv[1], sys.argv[2]), (sys.argv[3], sys.argv[4])):
    with open(path, "rb") as file:
        actual = hashlib.file_digest(file, "sha256").hexdigest()
    if actual.lower() != expected.lower():
        raise SystemExit(f"SDK SHA-256 mismatch: {path}")
PY
}

if [ "${1:-}" = "--help" ] && [ "${BASH_SOURCE[0]}" = "${0}" ]; then
  cat <<EOF
scripts/agent/lib.sh — shared env for the agent helpers.

  REPO         $REPO
  CACHE_ROOT   $CACHE_ROOT
  CHROME156    $CHROME156  $( [ -x "$CHROME156" ] && echo '(ok)' || echo '(MISSING)' )
  V8_ARCHIVE   ${V8_ARCHIVE:-'(not set)'}  $( [ -f "$V8_ARCHIVE" ] && echo '(exists)' || echo '(MISSING)' )
  TARGET_DIR   $TARGET_DIR

Override any of these with env vars of the same name before invoking a helper.
EOF
fi
