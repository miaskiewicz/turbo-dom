#!/usr/bin/env bash
# Changed-branch gate. Supply the verified V8 SDK variables as for normal Cargo tests.
# Usage: CARGO_TARGET_DIR=/path/to/cache scripts/parity-coverage.sh BASE [OUTPUT_PARENT]
set -euo pipefail
base="${1:?pass the base commit}"
root="$(cd "$(dirname "$0")/.." && pwd)"
run="$(mktemp -d "${2:-${TMPDIR:-/tmp}}/turbo-dom-branch-coverage.XXXXXX")"
cd "$root"
mkdir "$run/js"
node scripts/parity-branch-coverage.mjs prepare "$run/js"
# Branch instrumentation is still unstable. This opt-in wrapper covers tests
# and owned core/parser/layout libraries, including integration-test calls.
# SDK/dependency artifacts and ordinary builds do not use this wrapper.
RUSTC_BOOTSTRAP=1 RUSTC_WORKSPACE_WRAPPER="$root/scripts/parity-rustc-wrapper.sh" \
  cargo test -p turbo-dom -p turbo-dom-browser-env --features turbo-dom-browser-env/host-internals --lib --no-run --message-format=json \
  > "$run/build.json" 2> "$run/build.log"
python3 - "$run" <<'PY'
import json, os, pathlib, subprocess, sys
run = pathlib.Path(sys.argv[1])
binaries = {}
for line in (run / 'build.json').read_text().splitlines():
    message = json.loads(line)
    if message.get('executable'):
        binaries[message['target']['name']] = message['executable']
env = dict(os.environ, LLVM_PROFILE_FILE=str(run / '%m-%p.profraw'), TURBO_DOM_JS_COVERAGE_DIR=str(run / 'js'))
cases = [('turbo_dom', 'rtdom::tree::document_stream'), ('turbo_dom', 'rtdom::mutations')]
cases += [('turbo_dom_browser_env', name) for name in ['value_equality_tests', 'css_', 'ownership', 'computed_defaults_tests', 'svg_geometry', 'svg_length_tests', 'svg_matrix_tests', 'svg_interfaces_tests', 'canvas_objects_tests', 'canvas_capture_', 'html_media_events_match_chrome156_control', 'typed_om_tests', 'misc_surface_tests', 'chrome158_surface', 'platform_globals', 'observers', 'sanitizer_tests', 'xml_documents_tests', 'dom_implementation_tests', 'document_basics', 'key_order_tests', 'dom_traversal_tests', 'dom_traversal::native_tests', 'perf_gates_tests']]
for binary, name in cases:
    case_env = dict(env)
    # These cohorts check production globals or actual V8 Fast API reachability.
    # Chrome cohorts retain Istanbul; every cohort retains LLVM instrumentation.
    if name in ('key_order_tests', 'perf_gates_tests'):
        case_env.pop('TURBO_DOM_JS_COVERAGE_DIR', None)
    with (run / (name + '.log')).open('w') as log:
        subprocess.run([binaries[binary], name, '--test-threads=1'], env=case_env, stdout=log, stderr=subprocess.STDOUT, check=True)
    if 'running 0 tests' in (run / (name + '.log')).read_text():
        raise RuntimeError('Empty coverage cohort: ' + name)
sysroot = pathlib.Path(subprocess.check_output(['rustc', '--print', 'sysroot'], text=True).strip())
host = next(line.split(': ', 1)[1] for line in subprocess.check_output(['rustc', '-vV'], text=True).splitlines() if line.startswith('host: '))
llvm = sysroot / 'lib/rustlib' / host / 'bin'
subprocess.run([str(llvm / 'llvm-profdata'), 'merge', '-sparse', *map(str, run.glob('*.profraw')), '-o', str(run / 'merged.profdata')], check=True)
with (run / 'js/rust.json').open('w') as output:
    subprocess.run([str(llvm / 'llvm-cov'), 'export', binaries['turbo_dom'], '-object', binaries['turbo_dom_browser_env'], '-instr-profile=' + str(run / 'merged.profdata')], stdout=output, check=True)
PY
node scripts/parity-branch-coverage.mjs check "$run/js" "$base"
echo "Coverage artifacts: $run"
