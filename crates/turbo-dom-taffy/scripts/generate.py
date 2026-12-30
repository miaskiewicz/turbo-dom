#!/usr/bin/env python3
"""Reproduce the owned Taffy source offline from explicit, checksum-pinned inputs."""

import argparse
import hashlib
import io
import json
from pathlib import Path, PurePosixPath
import re
import shutil
import subprocess
import tarfile
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
MAX_FILES = 10000
MAX_BYTES = 64 * 1024 * 1024
NOTICES = ('LICENSE.md', 'LICENSE-CHROMIUM', 'NOTICE',
           'FLEX-CSS64-PROVENANCE.json', 'TURBO-DOM-DERIVATIVE.md')
REMOVED = ('Cargo.lock', 'Cargo.toml.orig', '.cargo_vcs_info.json')


class GenerationError(Exception):
    pass


def digest(data):
    return hashlib.sha256(data).hexdigest()


def load_pins():
    pins = json.loads((ROOT / 'pins.json').read_text())
    identity = (pins['package'], pins['library'], pins['upstream']['package'],
                pins['upstream']['version'], pins['upstream']['license'])
    if identity != ('turbo-dom-taffy', 'taffy', 'taffy', '0.8.3', 'MIT'):
        raise GenerationError('unexpected derivative/upstream identity')
    if not re.fullmatch(r'(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)', pins['version']):
        raise GenerationError('invalid independent derivative version')
    if pins['review']['status'] != 'source-generation-approved':
        raise GenerationError('parent source/package review is pending')
    return pins


def checked_archive(path, pins):
    data = path.read_bytes()
    if digest(data) != pins['input']['archive_sha256']:
        raise GenerationError('upstream archive SHA256 mismatch')
    return data


def member_path(member, prefix):
    path = PurePosixPath(member.name)
    if '\\' in member.name or ':' in member.name or path.is_absolute():
        raise GenerationError('nonportable archive path')
    if '..' in path.parts or '.' in member.name.split('/'):
        raise GenerationError('escaping archive path')
    if not path.parts or path.parts[0] != prefix:
        raise GenerationError('unexpected archive prefix')
    if not (member.isfile() or member.isdir()):
        raise GenerationError('linked or special archive member')
    return path


def checked_members(archive, prefix):
    members = archive.getmembers()
    if len(members) > MAX_FILES or sum(m.size for m in members) > MAX_BYTES:
        raise GenerationError('archive exceeds source bounds')
    paths = [member_path(member, prefix) for member in members]
    names = [path.as_posix().casefold() for path in paths]
    if len(set(names)) != len(names):
        raise GenerationError('duplicate or case-colliding archive member')
    regular = {p for m, p in zip(members, paths) if m.isfile()}
    if any(parent in regular for path in paths for parent in path.parents):
        raise GenerationError('archive file used as directory')
    return list(zip(members, paths))


def extract(data, pins, destination):
    prefix = f"{pins['upstream']['package']}-{pins['upstream']['version']}"
    with tarfile.open(fileobj=io.BytesIO(data), mode='r:gz') as archive:
        entries = checked_members(archive, prefix)
        for member, relative in entries:
            path = destination.joinpath(*relative.parts)
            if member.isdir():
                path.mkdir(parents=True, exist_ok=True)
            else:
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(archive.extractfile(member).read())
    return destination / prefix


def checked_patches(pins):
    for item in pins['review']['patches']:
        name = item['file']
        if Path(name).name != name:
            raise GenerationError('patch must use basename')
        path = ROOT / 'patches' / name
        if digest(path.read_bytes()) != item['sha256']:
            raise GenerationError('patch SHA256 mismatch')
        yield path


def source_hashes(root, files, key):
    for item in files:
        path = root / item['path']
        expected = item[key]
        if expected is None:
            if path.exists():
                raise GenerationError('unexpected preexisting patch file')
        elif not path.is_file() or digest(path.read_bytes()) != expected:
            raise GenerationError(f"patch source identity mismatch: {item['path']}")


def apply_patches(root, pins):
    files = pins['review']['files']
    source_hashes(root, files, 'baseSha256')
    for path in checked_patches(pins):
        subprocess.run(['git', 'apply', '--check', '--whitespace=error-all', str(path)], cwd=root, check=True)
        subprocess.run(['git', 'apply', '--whitespace=error-all', str(path)], cwd=root, check=True)
    source_hashes(root, files, 'proposedSha256')


def replace_once(text, old, new):
    if text.count(old) != 1:
        raise GenerationError(f'manifest identity is not unique: {old!r}')
    return text.replace(old, new)


def normalized_manifest(text, pins):
    replacements = {
        'name = "taffy"\nversion = "0.8.3"': f'name = "{pins["package"]}"\nversion = "{pins["version"]}"',
        'description = "A flexible UI layout library "': f'description = "{pins["description"]}"',
        'repository = "https://github.com/DioxusLabs/taffy"': f'repository = "{pins["repository"]}"',
        '    "FLEX-CSS64-PROVENANCE.json",': '    "FLEX-CSS64-PROVENANCE.json",\n    "TURBO-DOM-DERIVATIVE.md",',
    }
    for old, new in replacements.items():
        text = replace_once(text, old, new)
    if '[workspace]' in text:
        raise GenerationError('unexpected upstream workspace')
    return text + '\n[workspace]\n'


def check_dependencies(manifest):
    for section, dependencies in manifest.items():
        if section not in ('dependencies', 'dev-dependencies', 'build-dependencies'):
            continue
        for settings in dependencies.values():
            if isinstance(settings, dict) and any(k in settings for k in ('path', 'git', 'workspace')):
                raise GenerationError('nonpublishable dependency')


def check_manifest(manifest, pins):
    package = manifest['package']
    if (package['name'], package['version'], package['license']) != (
            pins['package'], pins['version'], 'MIT AND BSD-3-Clause'):
        raise GenerationError('generated package identity/license mismatch')
    if manifest['lib'] != {'name': 'taffy', 'path': 'src/lib.rs'} or manifest.get('workspace') != {}:
        raise GenerationError('standalone library identity mismatch')
    features = manifest['features']
    if features['css-unit-flex'] != ['std', 'flexbox'] or 'css-unit-flex' in features['default']:
        raise GenerationError('optional feature changed default capability')
    if not set(NOTICES).issubset(package['include']):
        raise GenerationError('packaged license/provenance missing')
    check_dependencies(manifest)


def check_preserved_manifest(before, after):
    for key in ('dependencies', 'dev-dependencies', 'build-dependencies'):
        if before.get(key) != after.get(key):
            raise GenerationError('upstream dependency changed')
    expected = dict(before['features'], **{'css-unit-flex': ['std', 'flexbox']})
    if after['features'] != expected:
        raise GenerationError('upstream features changed')


def provenance(pins):
    return ('# turbo-dom Taffy derivative\n\n'
            'Based on Taffy 0.8.3. Upstream MIT and Chromium BSD-3-Clause notices\n'
            'are preserved. Changes are maintained by turbo-dom, not upstream.\n'
            'Default floating allocation is unchanged. css-unit-flex is opt-in.\n'
            'Package/source generation is not native correctness or publication proof.\n\n'
            f'Upstream archive SHA256: {pins["input"]["archive_sha256"]}\n'
            f'Upstream VCS: {pins["upstream"]["vcs_sha"]}\n'
            f'Reviewed source patches: {json.dumps(pins["review"]["patches"], sort_keys=True)}\n')


def transform(root, pins):
    before = tomllib.loads((root / 'Cargo.toml').read_text())
    apply_patches(root, pins)
    cargo = root / 'Cargo.toml'
    text = normalized_manifest(cargo.read_text(), pins)
    after = tomllib.loads(text)
    check_manifest(after, pins)
    check_preserved_manifest(before, after)
    cargo.write_bytes(text.encode())
    for name in REMOVED:
        (root / name).unlink(missing_ok=True)
    (root / 'TURBO-DOM-DERIVATIVE.md').write_bytes(provenance(pins).encode())


def tree_sha256(root):
    digestor = hashlib.sha256()
    for path in sorted(root.rglob('*'), key=lambda p: p.relative_to(root).as_posix()):
        relative = path.relative_to(root).as_posix()
        if path.is_symlink():
            raise GenerationError('generated tree contains symlink')
        if relative == 'Cargo.lock' or relative.startswith('target/') or not path.is_file():
            continue
        digestor.update(relative.encode() + b'\0' + path.read_bytes() + b'\0')
    return digestor.hexdigest()


def verify_installed(output, pins):
    if output.is_symlink() or not output.is_dir():
        raise GenerationError('installed generated tree missing or linked')
    if tree_sha256(output) != pins['generated']['tree_sha256']:
        raise GenerationError('installed generated tree SHA256 mismatch')


def assemble(archive, pins, directory):
    root = extract(checked_archive(archive, pins), pins, directory)
    transform(root, pins)
    return root


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--archive', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument('--write', action='store_true')
    mode.add_argument('--check', action='store_true')
    args = parser.parse_args(argv)
    pins = load_pins()
    output = args.output.absolute()
    if args.write and output.exists():
        raise GenerationError('output must be fresh; never replace existing source')
    with tempfile.TemporaryDirectory(prefix='.taffy-source-', dir=output.parent) as temp:
        source = assemble(args.archive, pins, Path(temp))
        if tree_sha256(source) != pins['generated']['tree_sha256']:
            raise GenerationError('reproduced tree differs from reviewed source pin')
        if args.write:
            shutil.copytree(source, output)
        verify_installed(output, pins)
    print(json.dumps({'package': pins['package'], 'version': pins['version'],
                      'treeSha256': pins['generated']['tree_sha256'], 'mode': 'source-only'}))


if __name__ == '__main__':
    try:
        main()
    except (GenerationError, subprocess.CalledProcessError) as error:
        raise SystemExit(f'generate.py: {error}') from error
