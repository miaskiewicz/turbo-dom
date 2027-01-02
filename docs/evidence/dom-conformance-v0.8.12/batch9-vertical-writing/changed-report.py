#!/usr/bin/env python3
"""Report actual changed production source lines and mapped LLVM branch outcomes."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

root = Path.cwd()
folder = Path(sys.argv[1]).resolve()
base_ref = sys.argv[2] if len(sys.argv) > 2 else '8100a83a58f98886c93246902fd56223fc9d7c97'
llvm = Path('/Users/grzegorz/.rustup/toolchains/1.98.0-aarch64-apple-darwin/lib/rustlib/aarch64-apple-darwin/bin')
binary = json.loads((folder / 'unit-binary.json').read_text())['path']
assert hashlib.sha256(Path(binary).read_bytes()).hexdigest() == json.loads((folder / 'unit-binary.json').read_text())['sha256']
profiles = sorted(str(p) for p in folder.glob('unit-*.profraw'))
assert profiles
subprocess.run([str(llvm/'llvm-profdata'), 'merge', '-sparse', *profiles, '-o', str(folder/'unit.profdata')], check=True)
for name, args in [('unit.json', []), ('unit.lcov', ['-format=lcov'])]:
    with (folder/name).open('w') as stream:
        subprocess.run([str(llvm/'llvm-cov'), 'export', binary, '-instr-profile='+str(folder/'unit.profdata'), '--skip-functions', *args], stdout=stream, check=True)
records = {}
for record in (folder/'unit.lcov').read_text().split('end_of_record'):
    source = re.search(r'^SF:(.+)$', record, re.M)
    if source:
        records[str(Path(source[1]).resolve())] = record
paths = ['layout/writing.rs', 'layout/form_paint.rs', 'layout/value.rs', 'style/cascade.rs', 'cssom_view/scroll.rs', 'layout_snapshot/fixed_containing.rs', 'layout_snapshot/fixed_vertical.rs', 'live.rs']
rows = []
for short in paths:
    path = root/'crates/turbo-dom-layout/src'/short
    relative = str(path.relative_to(root))
    source = path.read_text()
    test_module = re.search(r'#\[cfg\(test\)\]\n(?:#\[[^\n]*\]\n)?mod ', source)
    cut = source[:test_module.start()].count('\n')+1 if test_module else len(source.splitlines())+1
    diff = subprocess.check_output(['git', 'diff', '--unified=0', base_ref, '--', relative], text=True)
    changed = set()
    if not diff and subprocess.run(['git', 'ls-files', '--error-unmatch', relative], capture_output=True).returncode:
        changed = set(range(1, cut))
    for line in diff.splitlines():
        if line.startswith('@@'):
            match = re.search(r'\+(\d+)(?:,(\d+))? ', line)
            start, length = int(match[1]), int(match[2] or 1)
            changed.update(range(start, start+length))
    changed = {n for n in changed if n < cut}
    record = records[str(path)]
    counts = {int(a): int(b) for a,b in re.findall(r'^DA:(\d+),(\d+)', record, re.M)}
    lines = sorted(changed & counts.keys())
    branches = [{'line': int(a), 'block': b, 'arm': c, 'hits': d} for a,b,c,d in re.findall(r'^BRDA:(\d+),([^,]+),([^,]+),([^\n]+)', record, re.M) if int(a) in changed]
    missing = [n for n in lines if counts[n] == 0]
    branch_missing = [b for b in branches if b['hits'] in ('0', '-')]
    rows.append({'source': relative, 'sourceSha256': hashlib.sha256(path.read_bytes()).hexdigest(), 'runtimePrefixSha256': hashlib.sha256(''.join(source.splitlines(keepends=True)[:cut-1]).encode()).hexdigest(), 'testModuleStart': cut, 'changedExecutableLines': lines, 'coveredLines': len(lines)-len(missing), 'missingLines': missing, 'branches': branches, 'missingBranches': branch_missing})
report = {'base': subprocess.check_output(['git','rev-parse',base_ref], text=True).strip(), 'files': rows,
    'lines': [sum(r['coveredLines'] for r in rows), sum(len(r['changedExecutableLines']) for r in rows)],
    'branchArms': [sum(len(r['branches'])-len(r['missingBranches']) for r in rows), sum(len(r['branches']) for r in rows)],
    'exclusions': 'Only cfg(test) modules; no production exclusions, skip markers, or floor changes.',
    'method': 'Actual layout unit binary only, LLVM22 source-branch instrumentation. MC/DC not measured. Exhaustive enum match patterns are not a separate mapped LLVM branch category; explicit mode/direction/round-trip tests supplement them. Complete-visit ID and usize arithmetic guards have source-level invariant proofs; impossible private states were not fabricated.',
    'binary': json.loads((folder/'unit-binary.json').read_text())}
(folder/'changed.json').write_text(json.dumps(report, indent=2)+'\n')
print(json.dumps({'lines': report['lines'], 'mappedBranchArms': report['branchArms'], 'missing': [{'source': r['source'], 'lines': r['missingLines'], 'branches': r['missingBranches']} for r in rows if r['missingLines'] or r['missingBranches']]}))
assert report['lines'][0] == report['lines'][1]
assert report['branchArms'][0] == report['branchArms'][1]
