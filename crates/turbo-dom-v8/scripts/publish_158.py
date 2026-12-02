#!/usr/bin/env python3
"""Publish the pinned 158 fork only after all eight extracted SDK contracts pass."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile
import time

import generate_158 as generator
import release_158 as release
import sdk_bundle_158 as sdk
from audit_release_158 import payload_digest
from verify_package_158 import CONTRACTS


def verify_matrix(root, pins):
    seen = set()
    reference = None
    for folder in sorted(root.iterdir()):
        execution = json.loads((folder / 'execution-receipt.json').read_text())
        package = json.loads((folder / 'package-receipt.json').read_text())
        pair = execution['target'], execution['variant']
        if pair in seen:
            raise ValueError('duplicate verified SDK pair')
        pin = sdk.sdk_pin(pins, *pair)
        raw = (folder / 'candidate.crate').read_bytes()
        checks = [execution.get('extractedContractsExecuted') is True,
                  execution.get('contracts') == list(CONTRACTS),
                  execution.get('generatedTreeSha256') == pins['generated']['tree_sha256'],
                  execution.get('archiveSha256') == pin['archive_sha256'],
                  execution.get('bindingSha256') == pin['src_binding_sha256'],
                  execution.get('logSha256') == sdk.digest(folder / 'contracts.log'),
                  execution.get('packageSha256') == sdk.digest(folder / 'candidate.crate'),
                  execution.get('packagePayloadSha256') == payload_digest(raw, pins),
                  package.get('cargoPackageVerified') is True,
                  package.get('archiveSha256') == sdk.digest(folder / 'candidate.crate'),
                  (package.get('verifiedTarget'), package.get('verifiedVariant')) == pair,
                  package.get('generatedTreeSha256') == pins['generated']['tree_sha256']]
        if not all(checks):
            raise ValueError('package/runtime proof mismatch: ' + str(pair))
        if reference is not None:
            release.require_same_distribution(reference, raw, pins)
        reference = raw
        seen.add(pair)
    if seen != sdk.MATRIX:
        raise ValueError('all eight exact target/variant execution records are required')
    return reference


def registry_verify(pins, candidate=None):
    actual = release.published_archive(pins)
    if actual is None:
        raise ValueError('V8 158 is not published')
    if candidate is None:
        # Reconstruct the exact normalized distribution, not just its name/version.
        import package_158
        with tempfile.TemporaryDirectory(prefix='v8-registry-identity-') as tmp:
            package_158.prepare(Path(tmp) / 'reference', generator.OUTPUT,
                                generator.source_archive(pins))
            candidate = (Path(tmp) / 'reference/target/package/turbo-dom-v8-158.0.0.crate').read_bytes()
    release.require_same_distribution(candidate, actual, pins)
    print('Registry V8 158 source bytes verified', flush=True)


def publish(root, pins):
    expected = verify_matrix(root, pins)
    source = generator.files(generator.OUTPUT)
    source.pop('Cargo.lock', None)
    if generator.tree_digest(source) != pins['generated']['tree_sha256']:
        raise ValueError('publication source differs from verified generated tree')
    actual = release.published_archive(pins)
    if actual is None:
        subprocess.run(['cargo', 'publish', '--manifest-path', str(generator.OUTPUT / 'Cargo.toml'),
                        '--allow-dirty'], check=True)
    else:
        release.require_same_distribution(expected, actual, pins)
    for attempt in range(30):
        if release.published_archive(pins) is not None:
            registry_verify(pins, expected)
            return
        time.sleep(10)
    raise ValueError("registry upload not visible after five minutes")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest='command', required=True)
    pub = commands.add_parser('publish')
    pub.add_argument('--evidence-root', required=True, type=Path)
    commands.add_parser('registry-verify')
    args = parser.parse_args()
    pins = json.loads(generator.PINS_PATH.read_text())
    generator.verify_native_patches(pins)
    if args.command == 'publish':
        publish(args.evidence_root, pins)
    else:
        registry_verify(pins)


if __name__ == '__main__':
    main()
