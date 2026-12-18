#!/usr/bin/env python3
"""Verify historical text without running its saved instructions."""
import argparse
import gzip
import hashlib
import json
from pathlib import Path, PurePosixPath
import subprocess

here = Path(__file__).resolve().parent
root = here.parent.parent
parser = argparse.ArgumentParser()
parser.add_argument('--source', type=Path, help='check the historical Git object, not HEAD')
parser.add_argument('--archive', type=Path, help='check alternate archive bytes')
args = parser.parse_args()
manifest = json.loads((here / 'retired-markdown-checkpoints-v1.json').read_text())
record = manifest['archive']
blob = (args.archive or root / record['path']).read_bytes()
sha = lambda value: hashlib.sha256(value).hexdigest()
assert len(blob) == record['bytes'] and sha(blob) == record['sha256'], 'archive hash mismatch'
packet = json.loads(gzip.decompress(blob))
assert packet['schema'] == manifest['schema'] == 1
assert packet['sourceCommit'] == manifest['sourceCommit']
assert packet['kind'] == manifest['kind']
assert len(packet['notes']) == manifest['count']
seen = set()
for note, expected in zip(packet['notes'], manifest['notes']):
    name = note['path']
    path = PurePosixPath(name)
    assert not path.is_absolute() and '..' not in path.parts and name not in seen, name
    seen.add(name)
    body = note['text'].encode()
    assert len(body) == note['bytes'] and sha(body) == note['sha256'], name
    assert {key: value for key, value in note.items() if key != 'text'} == expected, name
    if args.source:
        original = subprocess.check_output(['git', '-C', str(args.source), 'show', manifest['sourceCommit'] + ':' + name])
        assert original == body, name
assert sum(len(note['text'].splitlines()) for note in packet['notes']) == manifest['removedMarkdownLines']
print(json.dumps({'notes': len(seen), 'lines': manifest['removedMarkdownLines'], 'source': manifest['sourceCommit'], 'archiveSha256': sha(blob), 'scope': 'historical source text only; not active instructions or current acceptance'}))
