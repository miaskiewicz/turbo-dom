#!/usr/bin/env python3
"""Package and test a version-only extracted consumer. Offline; never upload.

Caller grants the native lease and supplies an existing owned target. Dependency
source is read-only. Private Cargo home/vendor receipts live in the fresh output.
"""

import argparse
import hashlib
import importlib.util
import json
import os
import re
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('generate', ROOT / 'scripts/generate.py')
g = importlib.util.module_from_spec(spec)
spec.loader.exec_module(g)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(command, log, cwd, env):
    with log.open('wb') as stream:
        result = subprocess.run(command, cwd=cwd, env=env, stdout=stream, stderr=subprocess.STDOUT)
    record = {'argv': command, 'cwd': str(cwd), 'exit': result.returncode, 'logSha256': digest(log)}
    log.with_suffix('.command.json').write_text(json.dumps(record, indent=2) + '\n')
    if result.returncode:
        raise RuntimeError(f'command failed; see {log}')


def test_result(log, expected, names=None, allow_filtered=False):
    text = log.read_text()
    pattern = (r'test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; '
               r'(\d+) measured; (\d+) filtered out;')
    rows = re.findall(pattern, text)
    if any(status != 'ok' or int(failed) or int(ignored) or int(measured)
           for status, _, failed, ignored, measured, _ in rows):
        raise RuntimeError(f'failed/ignored selected UNIT result: {log}')
    if not allow_filtered and any(int(filtered) for *_, filtered in rows):
        raise RuntimeError(f'unexpected filtered UNIT result: {log}')
    positive = [int(passed) for _, passed, *_ in rows if int(passed)]
    if positive != [expected]:
        raise RuntimeError(f'wrong/empty selected UNIT result: {log}')
    if names is not None:
        test_inventory(text, names)


def test_inventory(text, names):
    rows = re.findall(r'^test (.+?) \.\.\. (ok|ignored|FAILED)(?: |$)', text, re.MULTILINE)
    if sorted(rows) != sorted((name, 'ok') for name in names):
        raise RuntimeError('actual UNIT names/statuses differ from exact source inventory')


def packaged_unit_names():
    names = json.loads((ROOT / 'tests/unit-inventory.json').read_text())
    if len(names) != 118 or len(set(names)) != 118:
        raise RuntimeError('exact packaged UNIT inventory must contain118 unique source-qualified names')
    return names


def mirror_dependencies(source, destination):
    destination.mkdir()
    count = 0
    for path in sorted(source.iterdir()):
        if path.name.startswith(('turbo-dom-taffy-', 'taffy-0.8.3')):
            continue
        if path.is_dir() and (path / '.cargo-checksum.json').is_file():
            # Directory sources are immutable inputs, never build/output locations.
            (destination / path.name).symlink_to(path.resolve(), target_is_directory=True)
            count += 1
    if not count:
        raise RuntimeError('no checksummed offline dependency source supplied')
    return count


def extract_package(archive, into, prefix):
    with tarfile.open(archive, mode='r:gz') as package:
        entries = g.checked_members(package, prefix)
        for member, relative in entries:
            path = into.joinpath(*relative.parts)
            if member.isdir():
                path.mkdir(parents=True, exist_ok=True)
            else:
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(package.extractfile(member).read())
    root = into / prefix
    files = {path.relative_to(root).as_posix(): digest(path)
             for path in root.rglob('*') if path.is_file()}
    (root / '.cargo-checksum.json').write_text(json.dumps({'files': files, 'package': digest(archive)}))
    return root


def package_manifest(extracted, source, pins):
    manifest = tomllib.loads((extracted / 'Cargo.toml').read_text())
    package = manifest['package']
    if (package['name'], package['version'], package['license']) != (
            pins['package'], pins['version'], 'MIT AND BSD-3-Clause'):
        raise RuntimeError('packaged identity/license mismatch')
    if manifest['lib']['name'] != 'taffy':
        raise RuntimeError('packaged library alias changed')
    g.check_dependencies(manifest)
    expected = tomllib.loads((source / 'Cargo.toml').read_text())
    if manifest['features'] != expected['features']:
        raise RuntimeError('package features changed')
    for key in ('dependencies', 'dev-dependencies', 'build-dependencies'):
        if manifest.get(key) != expected.get(key):
            raise RuntimeError('package dependencies changed')
    for name in g.NOTICES:
        if digest(extracted / name) != digest(source / name):
            raise RuntimeError('packaged license/provenance changed')
    return manifest


def create_consumer(root, pins, vendor):
    (root / 'src').mkdir(parents=True)
    (root / '.cargo').mkdir()
    (root / '.cargo/config.toml').write_text(
        '[source.crates-io]\nreplace-with = "proof"\n[source.proof]\ndirectory = '
        + json.dumps(str(vendor)) + '\n[net]\noffline = true\n')
    (root / 'Cargo.toml').write_text(
        '[package]\nname="taffy-owned-package-consumer"\nversion="0.0.0"\nedition="2021"\n'
        '[workspace]\n[features]\nowned-css64=["owned/css-unit-flex"]\n[dependencies]\n'
        'owned={package="' + pins['package'] + '",version="=' + pins['version'] + '"}\n'
        'stock={package="taffy",version="=0.8.3"}\n')
    shutil.copyfile(ROOT / 'tests/consumer.rs', root / 'src/lib.rs')


def require_outside_workspace(output):
    for parent in output.parents:
        cargo = parent / 'Cargo.toml'
        if cargo.is_file() and 'workspace' in tomllib.loads(cargo.read_text()):
            raise RuntimeError('package proof output must be outside an ancestor Cargo workspace')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--archive', type=Path, required=True)
    parser.add_argument('--source', type=Path, required=True)
    parser.add_argument('--dependency-vendor', type=Path, required=True)
    parser.add_argument('--target-dir', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--jobs', type=int, choices=(1, 2), default=1)
    args = parser.parse_args()
    pins = g.load_pins()
    g.verify_installed(args.source, pins)
    g.checked_archive(args.archive, pins)
    target = args.target_dir.resolve()
    if not target.is_dir():
        raise RuntimeError('supply the existing parent-approved owned target')
    out = args.output.absolute()
    require_outside_workspace(out)
    out.mkdir(parents=True, exist_ok=False)
    home = out / 'cargo-home'
    home.mkdir()
    vendor = out / 'vendor'
    linked = mirror_dependencies(args.dependency_vendor.resolve(), vendor)
    extract_package(args.archive, vendor, 'taffy-0.8.3')
    config = ('[source.crates-io]\nreplace-with="proof"\n[source.proof]\ndirectory='
              + json.dumps(str(vendor)) + '\n[net]\noffline=true\n')
    (home / 'config.toml').write_text(config)
    env = dict(os.environ, CARGO_HOME=str(home), CARGO_TARGET_DIR=str(target), CARGO_BUILD_JOBS=str(args.jobs))
    source = out / 'source'
    shutil.copytree(args.source, source, ignore=shutil.ignore_patterns('target', 'Cargo.lock'))
    run(['cargo', 'package', '--offline', '--allow-dirty', f'-j{args.jobs}'], out / 'package.log', source, env)
    name = f'{pins["package"]}-{pins["version"]}'
    artifact = target / 'package' / f'{name}.crate'
    archive = out / artifact.name
    shutil.copyfile(artifact, archive)
    extracted = extract_package(archive, vendor, name)
    package_manifest(extracted, source, pins)
    consumer = out / 'consumer'
    create_consumer(consumer, pins, vendor)
    common = ['cargo', 'test', '--offline', f'-j{args.jobs}']
    run(common, out / 'default-floating.log', consumer, env)
    floating = ['default_floating_layout_matches_stock_bits']
    test_result(out / 'default-floating.log', 1, floating)
    run(common + ['--features', 'owned-css64'], out / 'enabled-floating.log', consumer, env)
    enabled = floating + ['enabled_build_capability_keeps_default_policy_floating']
    test_result(out / 'enabled-floating.log', 2, enabled)
    run(['cargo', 'test', '--offline', f'-j{args.jobs}', '--lib', '--features', 'css-unit-flex'],
        out / 'extracted-unit.log', extracted, env)
    test_result(out / 'extracted-unit.log', 118, packaged_unit_names())
    run(['cargo', 'check', '--offline', f'-j{args.jobs}', '--no-default-features', '--features', 'alloc,flexbox'],
        out / 'no-default.log', extracted, env)
    lock = tomllib.loads((consumer / 'Cargo.lock').read_text())
    entry = next(package for package in lock['package'] if package['name'] == pins['package'])
    if entry.get('checksum') != digest(archive) or not entry.get('source', '').startswith('registry+'):
        raise RuntimeError('consumer did not resolve actual extracted registry-version package')
    result = {'package': entry, 'archiveSha256': digest(archive),
              'sourceTreeSha256': pins['generated']['tree_sha256'],
              'noticeSha256': {name: digest(extracted / name) for name in g.NOTICES},
              'jobs': args.jobs, 'readOnlyDependencyDirectories': linked, 'globalCargoCacheWritten': False,
              'versionOnlyConsumer': True, 'defaultAndEnabledFloatingBitParity': True,
              'actualExtractedUnitCount': 118, 'extractedUnitsPassed': True, 'noDefaultAllocFlexCheckPassed': True,
              'registryPublished': False, 'nativeAdapterAcceptance': False,
              'scope': 'Local extracted Cargo directory source, not registry availability or whole #674'}
    (out / 'RESULT.json').write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
