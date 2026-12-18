"""Check retained evidence only; launch no test processes."""
from pathlib import Path
import gzip
import hashlib
import json

root = Path(__file__).resolve().parent
manifest = json.loads((root / 'hashes.json').read_text())
for name, entry in manifest.items():
    data = (root / name).read_bytes()
    assert len(data) == entry['bytes'], name
    assert hashlib.sha256(data).hexdigest() == entry['sha256'], name

reports = {}
for engine in ['npm', 'browserenv', 'chrome']:
    data = gzip.decompress((root.parent / 'rerun-wpt-9a5b1cb47' / f'{engine}-report.json.gz').read_bytes())
    reports[engine] = json.loads(data)
rows = json.loads((root / 'exact-three-diagnostics.json').read_text())['rows']
assert len(rows) == 3
for row in rows:
    engine = 'browserenv' if row['engine'] == 'browserEnv' else row['engine']
    old = next(item for item in reports[engine]['reports'] if item['file'] == row['file'])
    assert old['outcome'] == 'timeout'
    assert row['status'] == 0 and row['error'] is None
    assert row['result']['complete']['status'] == 0
    assert row['execution']['timeoutMs'] == 15000
    assert row['result']['resources'] == old['resources']

chrome = json.loads((root / 'real-playwright-cleanup.json').read_text())
assert chrome['browser'] is not None
assert len(chrome['before']) == 5 and not chrome['after']
assert all(item['pgid'] == chrome['browser']['pid'] for item in chrome['before'])
assert chrome['snapshotError'] is None
assert chrome['errorCode'] == 'ETIMEDOUT'
assert chrome['execution']['timeoutMs'] == 4000
assert chrome['status'] == 143 and chrome['signal'] is None
assert not chrome['execution']['cleanup']['errors']
summary = json.loads((root / 'verification.json').read_text())
assert summary['historicalCause'] == 'unknown'
assert summary['originalBatteriesReplaced'] is False
print('Archive hashes, exact retry resources, and scoped Chrome cleanup record verified.')
