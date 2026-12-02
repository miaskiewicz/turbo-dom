#!/usr/bin/env python3
"""Restore only the permanent, checksum-pinned Chrome 158 release SDK."""
import argparse
import json
from pathlib import Path
import tarfile
import tempfile
import urllib.request

import generate_158 as generator
import sdk_bundle_158 as sdk

RELEASES = 'https://github.com/miaskiewicz/turbo-dom/releases/download/'
MANIFEST = generator.ROOT / 'sdk-release-158.json'


def asset_base(manifest, pins):
    if manifest.get('version') != pins['version']:
        raise ValueError('release SDK crate version differs from active pins')
    tag = 'turbo-dom-v8-' + pins['version']
    if 'deliveryRevision' in manifest:
        revision = manifest['deliveryRevision']
        if type(revision) is not int or revision < 1:
            raise ValueError('SDK delivery revision must be a positive integer')
        tag += '-sdk.' + str(revision)
    return RELEASES + tag + '/'


def unpack(archive, output, target):
    expected = {'sdk.json', 'src_binding.rs',
                'rusty_v8.lib' if target.endswith('windows-msvc') else 'librusty_v8.a'}
    with tarfile.open(archive, 'r:gz') as source:
        members = source.getmembers()
        if (len(members) != 3 or {m.name for m in members} != expected
                or any(not m.isfile() or not 0 < m.size <= 1024**3 for m in members)):
            raise ValueError('unsafe release SDK inventory')
        output.mkdir(parents=True, exist_ok=False)
        for member in members:
            with source.extractfile(member) as src, (output / member.name).open('wb') as dst:
                import shutil
                shutil.copyfileobj(src, dst)


def restore(output, target, variant):
    pins = json.loads(generator.PINS_PATH.read_text())
    manifest = json.loads(MANIFEST.read_text())
    if manifest['sourceIdentity'] != sdk.identity(pins):
        raise ValueError('release SDK source identity differs from active pins')
    base = asset_base(manifest, pins)
    sdk.sdk_pin(pins, target, variant)
    matches = [r for r in manifest['assets'] if (r['target'], r['variant']) == (target, variant)]
    if len(matches) != 1:
        raise ValueError('release SDK pair is missing or duplicated')
    record = matches[0]
    expected_name = f'turbo-dom-v8-{pins["version"]}-{target}-{variant}.tar.gz'
    if record['asset'] != expected_name:
        raise ValueError('release asset name differs')
    if output.exists():
        return sdk.verify(output, target, variant, pins)
    with tempfile.TemporaryDirectory(prefix='v8-release-sdk-') as tmp:
        archive = Path(tmp) / 'sdk.tar.gz'
        request = urllib.request.Request(base + expected_name, headers={'User-Agent': 'turbo-dom-v8-release'})
        with urllib.request.urlopen(request, timeout=120) as src, archive.open('wb') as dst:
            import shutil
            shutil.copyfileobj(src, dst)
        if archive.stat().st_size != record['bytes'] or sdk.digest(archive) != record['sha256']:
            raise ValueError('release asset size or SHA-256 differs')
        unpack(archive, output, target)
    return sdk.verify(output, target, variant, pins)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--out', required=True, type=Path)
    p.add_argument('--target', required=True)
    p.add_argument('--variant', required=True, choices=('default', 'simdutf'))
    args = p.parse_args()
    for key, value in restore(args.out.resolve(), args.target, args.variant).items():
        print(f'{key}={value}')


if __name__ == '__main__':
    main()
