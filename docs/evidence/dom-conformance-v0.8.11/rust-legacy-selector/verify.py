#!/usr/bin/env python3
import gzip, hashlib, json, pathlib, subprocess
root = pathlib.Path(__file__).resolve().parent
manifest = json.loads((root / 'manifest.json').read_text())
sha = lambda value: hashlib.sha256(value).hexdigest()
for name, expected in manifest['sidecarSha256'].items():
    assert sha((root / name).read_bytes()) == expected, name
archive = (root / 'raw-proof.json.gz').read_bytes()
assert sha(archive) == manifest['rawArchiveSha256']
files = json.loads(gzip.decompress(archive))
assert set(files) == set(manifest['rawFilesSha256'])
for name, text in files.items():
    assert sha(text.encode()) == manifest['rawFilesSha256'][name], name
counts = {mode: [0, 0] for mode in ['chrome-158', 'spec']}
baseline = {(row['mode'], row['report']['file']): row['report'] for row in json.loads(files['baseline/reports.json'])}
gains = 0
for name, text in files.items():
    if not name.startswith('wpt/') or name.endswith('summary.json'):
        continue
    mode = 'spec' if name.startswith('wpt/spec-') else 'chrome-158'
    run = json.loads(text)['run']
    assert run['status'] == 0
    controls = [row for row in run['execution']['trace'] if row['stage'] == 'dom-conformance']
    assert controls and all(row['engine'] == 'browserEnv' and row['mode'] == mode and row['accepted'] == (mode == 'spec') for row in controls)
    report = json.loads(run['stdout'])
    assert report['complete']['status'] == 0
    assert report['resources'] == manifest['wptResources'][report['file']]
    old = baseline[(mode, report['file'])]
    assert old['resources'] == report['resources']
    before = {row['name']: row['status'] for row in old['results']}
    assert len(before) == len(report['results'])
    for row in report['results']:
        previous = before.pop(row['name'])
        if previous != row['status']:
            assert mode == 'spec' and previous == 1 and row['status'] == 0
            gains += 1
    assert not before
    for row in report['results']:
        assert row['status'] in [0, 1]
        counts[mode][row['status']] += 1
assert counts == {'chrome-158': [76, 5], 'spec': [81, 0]} and gains == 4
summary = json.loads(files['wpt/summary.json'])
assert len(summary) == 4
assert sum(len(row['changes']) for row in summary if row['mode'] == 'spec') == 4
assert all(change['before'] == 1 and change['after'] == 0 for row in summary for change in row['changes'])
assert all(not row['changes'] for row in summary if row['mode'] == 'chrome-158')
try:
    repo = subprocess.check_output(['git', '-C', str(root), 'rev-parse', '--show-toplevel'], stderr=subprocess.DEVNULL).decode().strip()
except (OSError, subprocess.CalledProcessError):
    repo = None
if repo:
    for path, expected in manifest['sourceSha256'].items():
        data = subprocess.check_output(['git', '-C', repo, 'show', manifest['sourceCommit'] + ':' + path])
        assert sha(data) == expected, path
print(json.dumps({'verified': True, 'packedFiles': len(files), 'originalRowsPerMode': 81, 'specGains': 4, 'regressions': 0, 'sourceCommitChecked': bool(repo)}))
