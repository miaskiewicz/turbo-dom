#!/usr/bin/env python3
import gzip, hashlib, json, pathlib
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
    for row in report['results']:
        assert row['status'] in [0, 1]
        counts[mode][row['status']] += 1
    if report['file'].endswith('.window.js'):
        assert report['domConformance'] == mode
        assert report['windowHost']['basePolicy'] == mode
        assert report['windowHost']['model'] == 'native-seeded-http-xml-clone-v2'
assert counts == {'chrome-158': [428, 9], 'spec': [437, 0]}
print(json.dumps({'verified': True, 'packedFiles': len(files), 'originalRowsPerMode': 437, 'specGains': 9, 'regressions': 0}))
