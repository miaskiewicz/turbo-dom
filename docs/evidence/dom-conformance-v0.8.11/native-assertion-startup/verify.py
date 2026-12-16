#!/usr/bin/env python3
"""Read-only checks for the bounded native host proof. No native run needed."""
import argparse
import collections
import gzip
import hashlib
import io
import json
from pathlib import Path, PurePosixPath
import re
import subprocess
import tarfile

here = Path(__file__).resolve().parent
parser = argparse.ArgumentParser()
parser.add_argument('--source', type=Path, help='also check the cited Git source object, not current HEAD')
parser.add_argument('--binary', type=Path, help='optionally hash the reused native binary')
args = parser.parse_args()
manifest = json.loads((here / 'manifest.json').read_text())
sha = lambda value: hashlib.sha256(value).hexdigest()
raw = {}
for name, record in manifest['files'].items():
    path = PurePosixPath(name)
    assert not path.is_absolute() and '..' not in path.parts, name
    data = (here / name).read_bytes()
    assert sha(data) == record['sha256'], name
    if name.endswith('.gz'):
        data = gzip.decompress(data)
        assert sha(data) == record['rawSha256'] and len(data) == record['rawBytes'], name
    raw[name] = data
assert {p.name for p in here.iterdir() if p.is_file()} == set(manifest['files']) | {'manifest.json'}
with tarfile.open(fileobj=io.BytesIO(raw['source.tar.gz'])) as archive:
    members = archive.getmembers()
    assert all(member.isfile() for member in members)
    assert [member.name for member in members] == list(manifest['sourceFiles'])
    sources = {member.name: archive.extractfile(member).read() for member in members}
    for name, data in sources.items():
        assert sha(data) == manifest['sourceFiles'][name], name
contract = json.loads(sources['harness/dom-wpt/native-assertion-startup.test.mjs'].decode().split('const cases=', 1)[1].split(';\nconst sha=', 1)[0])
assert contract == manifest['cases'] and len(contract) == 13
canonical = json.loads(sources['harness/dom-wpt/fixtures/native-assertion-delivery-canonical.json'])['receipt']['observations']
cases = {case['variant']: case for case in contract}
records = json.loads(raw['final-replays.json.gz'])
assert len(records) == 26
counts = collections.Counter()
pairs = set()
for row in records:
    mode, variant, data = row['mode'], row['variant'], row['data']
    assert mode in ('chrome-158', 'spec') and (mode, variant) not in pairs
    pairs.add((mode, variant))
    case = cases[variant]
    assert row['status'] == 0 and not row.get('error') and row['stderr'] == ''
    assert data.get('outcome') is None and data['complete']['status'] == 0
    assert data['file'] == case['file'] and data['resources'] == case['resources']
    assert len(data['results']) == case['count']
    counts.update(str(result['status']) for result in data['results'])
    proof = data['assertionHost']
    assert proof['model'] == 'measured-canonical-assertion-throws-v3'
    assert proof['engineRoots'] is True and proof['assertionRoot'] is True and proof['registrationRoot'] is True
    assert proof['observations'] == canonical
    captures = manifest['captures']
    if data['file'] == captures['setupSource']:
        assert proof['captureSha256'] == captures['setup']
        assert proof['setupScriptSha256'] == captures['setupScript']
        assert data['resources'][data['file']] == captures['setupResource']
    else:
        assert proof['captureSha256'] == captures['standard'] and 'setupScriptSha256' not in proof
    receipts = re.findall(r'^turbo-dom-wpt-conformance:(.+)$', data['host'], re.M)
    assert len(receipts) == 1
    receipt = json.loads(receipts[0])
    assert receipt == {'engine': 'browserEnv', 'mode': mode, 'control': 'pi-replacement-character', 'accepted': mode == 'spec'}
    if data['file'] == 'dom/nodes/Node-contains-xml.xml':
        assert data['classicHost']['contextualFragment'] == 'present'
    if '?mode=' in variant:
        assert data['queryHost']['variant'] == variant
        assert data['nativeLoadProof']['observed'] == 1 and data['nativeLoadProof']['failed'] is False
        assert len(data['nativeLoadAssertions']['assertionResults']) == 9
assert counts == collections.Counter(manifest['expected']['rawStatuses'])
original = [json.loads(line)['report'] for line in raw['original-errors.jsonl.gz'].splitlines()]
assert len(original) == 13 and {row['variant'] for row in original} == set(cases)
assert collections.Counter(row['reason'] for row in original) == {
    'native assertion helper startup unverified': 9,
    'native assertion failure delivery unverified': 3,
    'missing classic host evidence': 1,
}
assert all(row['outcome'] == 'harness-error' for row in original)
for name, tests in [('native-startup-live-controls-v6.log.gz', 10), ('native-startup-existing-live-v1.log.gz', 21), ('native-startup-range-live-v1.log.gz', 9)]:
    log = raw[name].decode()
    assert f'ℹ tests {tests}\n' in log and f'ℹ pass {tests}\n' in log and 'ℹ fail 0\n' in log and 'ℹ skipped 0\n' in log, name
log = raw['native-startup-normal-commit-v1.log.gz'].decode()
for field, value in [('tests', 2514), ('pass', 2511), ('fail', 0), ('skipped', 1), ('todo', 2)]:
    assert f'ℹ {field} {value}\n' in log
assert re.search(r'all files\s*\|\s*100\.00\s*\|\s*97\.38\s*\|\s*100\.00', log)
assert 'PASS all26 full consumer admissions;114 raw rows unchanged' in raw['native-startup-full-consumer-check-v7.log.gz'].decode()
build = json.loads(raw['native-build-provenance.json.gz'])
assert build['sourceCommit'] == manifest['nativeBinary']['sourceCommit']
assert build['artifacts']['wpt_document_probe'] == manifest['nativeBinary']['sha256']
assert build['sourceStatus'] == 'clean'
if args.source:
    def git(*parts):
        return subprocess.check_output(['git', '-C', str(args.source), *parts])
    assert git('rev-parse', manifest['sourceCommit'] + '^{tree}').decode().strip() == manifest['sourceTree']
    for name, digest in manifest['sourceFiles'].items():
        assert sha(git('show', manifest['sourceCommit'] + ':' + name)) == digest, name
    changed = git('diff', '--name-only', manifest['nativeBinary']['sourceCommit'] + '..' + manifest['sourceCommit'], '--', *manifest['nativeBinary']['nativeInputPathspecs']).decode().splitlines()
    assert changed == manifest['nativeBinary']['changedNativeInputs'] == []
if args.binary:
    assert sha(args.binary.read_bytes()) == manifest['nativeBinary']['sha256']
print(f"PASS {len(manifest['files'])} file hashes; {len(sources)} source files; 26 runs; 114 raw rows; 26 mode receipts")
