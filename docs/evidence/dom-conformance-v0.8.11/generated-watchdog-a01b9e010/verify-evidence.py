#!/usr/bin/env python3
import hashlib
import json
from pathlib import Path
import subprocess

folder = Path(__file__).resolve().parent
manifest = json.loads((folder / 'hashes.json').read_text())
for name, expected in manifest.items():
    data = (folder / name).read_bytes()
    assert len(data) == expected['bytes'], name
    assert hashlib.sha256(data).hexdigest() == expected['sha256'], name
meta = json.loads((folder / 'metadata.json').read_text())
for name, expected in meta['sourceSha256'].items():
    data = subprocess.check_output(['git', 'show', meta['codeCommit'] + ':' + name], cwd=folder)
    assert hashlib.sha256(data).hexdigest() == expected, name
comparison = json.loads((folder / 'comparison.json').read_text())
assert comparison['sourceBase'] == meta['sourceBase']
assert comparison['wptRevision'] == 'e4262470e942d456c363f674c6b5eec749845aca'
assert comparison['fixtureBudgetMs'] == 15000
assert comparison['binary']['sha256Before'] == comparison['binary']['sha256After']
old, new = comparison['rows']
assert [old['version'], new['version']] == ['old', 'new']
worker = 'harness/dom-wpt/nodes-generated-worker.mjs'
old_bytes = subprocess.check_output(['git', 'show', meta['sourceBase'] + ':' + worker], cwd=folder)
assert hashlib.sha256(old_bytes).hexdigest() == old['workerSha256']
assert new['workerSha256'] == meta['sourceSha256'][worker]
assert old['stdout'] == new['stdout']
for row in [old, new]:
    assert row['status'] == 0 and row['error'] is None
    result = json.loads(row['stdout'])
    assert result['resources'] == comparison['resources']
    assert result['complete']['status'] == 0
    assert [test['status'] for test in result['results']] == [0, 0, 1]
    assert any(event['stage'] == 'exit' for event in row['execution']['trace'])
assert comparison['resources']['resources/testharness.js'] == '7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa'
for name, count in [('focused-tests.log', 27), ('worker-runner-tests.log', 12)]:
    log = (folder / name).read_text()
    assert f'ℹ pass {count}\n' in log
    assert 'ℹ fail 0\n' in log and 'ℹ skipped 0\n' in log
log = (folder / 'commit-hook.log').read_text()
assert 'ℹ pass 1886\n' in log and 'ℹ fail 0\n' in log
assert 'ℹ skipped 1\n' in log and 'ℹ todo 2\n' in log
assert '100.00 |    97.33 |  100.00' in log
assert '[pre-commit] ✓ tests pass, coverage + conformance gates met' in log
print('Verified retained hashes, committed source, identical diagnostic reports, 27 focused checks, 12 runner checks and normal hook.')
