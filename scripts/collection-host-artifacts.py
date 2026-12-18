#!/usr/bin/env python3
"""Assemble the one qualified collection payload. Structural checks are not execution proof."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import struct

REPO = Path(__file__).resolve().parents[1]
PLAN = Path('native-collections/inventory.json')
TARGET = 'darwin-arm64'
SCOPE = 'Explicit HTMLCollection public-V8 prototype only; no cross-platform or full WebIDL claim'
STEM = 'collection-host.node-v147.darwin-arm64.node'
NAMES = {STEM, STEM + '.json'}
SOURCES = {'sourceSha256': Path('native-collections/collection_host.cc'),
           'builderSha256': Path('scripts/agent/build-collection-host.mjs'),
           'toolchainResolverSha256': Path('scripts/agent/collection-host-toolchain.mjs'), 'inventorySha256': PLAN}
HEADERS = {'node.h', 'node_version.h', 'v8.h', 'v8-version.h', 'v8-function-callback.h', 'v8-template.h', 'v8-object.h'}
FIELDS = {'scope', 'available', 'apiVersion', 'node', 'v8', 'nodeAbi', 'target', 'pointerCompression', 'sandbox',
          'macosDeploymentTarget', 'nodeExecutableSha256', 'binarySha256', 'compilerVersion', 'command', 'headerSha256', 'controls', 'sdkPath', *SOURCES}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def object_pairs(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError('duplicate JSON key: ' + key)
        result[key] = value
    return result


def invalid_constant(value):
    raise ValueError('invalid JSON constant: ' + value)


def read_json(path):
    return json.loads(path.read_text(encoding='utf8'), object_pairs_hook=object_pairs, parse_constant=invalid_constant)


def read_plan(root):
    plan = read_json(root / PLAN)
    expected = {'schema': 1, 'apiVersion': 2, 'nodeVersion': '26.11.0', 'nodeAbi': '147',
                'v8Version': '14.6.202.34-node.37', 'pointerCompression': 0, 'sandbox': 0,
                'macosDeploymentTarget': '13.5', 'targets': [TARGET], 'scope': 'Qualified macOS arm64 public-V8 HTMLCollection host only; other hosts retain the JS fallback'}
    if not isinstance(plan, dict) or set(plan) != set(expected):
        raise ValueError('collection inventory fields mismatch')
    for key, value in expected.items():
        if type(plan[key]) is not type(value) or plan[key] != value:
            raise ValueError('unreviewed collection inventory: ' + key)
    return plan


def owned_directory(root, relative):
    root = root.resolve()
    current = root
    for part in Path(relative).parts:
        current = current / part
        if current.is_symlink():
            raise ValueError('symlink collection directory: ' + str(current))
    if not current.resolve().is_relative_to(root):
        raise ValueError('collection directory escapes package')
    return current


def artifact_map(directory, recursive=False):
    if directory.is_symlink() or not directory.is_dir():
        raise ValueError('non-directory collection artifacts')
    result = {}
    for path in directory.rglob('*') if recursive else directory.iterdir():
        if path.is_symlink():
            raise ValueError('symlink collection artifact: ' + str(path))
        if not path.is_file():
            continue
        if not recursive and (path.suffix not in ('.node', '.json') or path.name == 'inventory.json'):
            continue
        if path.stat().st_size == 0:
            raise ValueError('empty collection artifact: ' + path.name)
        if path.name in result:
            raise ValueError('duplicate collection artifact: ' + path.name)
        result[path.name] = path
    return result


def sha_field(value):
    return isinstance(value, str) and re.fullmatch('[0-9a-f]{64}', value) is not None


def check_macho(data):
    if len(data) < 32 or struct.unpack_from('<II', data) != (0xFEEDFACF, 0x0100000C) or struct.unpack_from('<I', data, 12)[0] != 8:
        raise ValueError('collection binary machine mismatch')
    count, size = struct.unpack_from('<II', data, 16)
    end = 32 + size
    if not count or count > size // 8 or end > len(data):
        raise ValueError('collection Mach-O load commands truncated')
    offset = 32
    minimums = []
    for _ in range(count):
        if offset + 8 > end:
            raise ValueError('collection Mach-O load command missing')
        command, length = struct.unpack_from('<II', data, offset)
        if length < 8 or length % 8 or offset + length > end:
            raise ValueError('collection Mach-O load command invalid')
        if command == 0x32:  # LC_BUILD_VERSION
            if length < 24 or struct.unpack_from('<I', data, offset + 8)[0] != 1:
                raise ValueError('collection build platform is not macOS')
            minimums.append(struct.unpack_from('<I', data, offset + 12)[0])
        elif command == 0x24:  # LC_VERSION_MIN_MACOSX
            if length < 16:
                raise ValueError('collection minimum OS command truncated')
            minimums.append(struct.unpack_from('<I', data, offset + 8)[0])
        offset += length
    if offset != end or minimums != [(13 << 16) | (5 << 8)]:
        raise ValueError('collection binary deployment target must be exactly macOS 13.5')


def check_files(root, plan, files):
    if set(files) != NAMES:
        raise ValueError('collection inventory mismatch: missing, extra or wrong target/ABI')
    binary = files[STEM]
    data = binary.read_bytes()
    check_macho(data)
    record = read_json(files[STEM + '.json'])
    if not isinstance(record, dict) or set(record) != FIELDS:
        raise ValueError('collection receipt fields mismatch')
    expected = {'scope': SCOPE, 'available': True, 'apiVersion': 2, 'node': 'v26.11.0', 'v8': plan['v8Version'],
                'nodeAbi': '147', 'target': TARGET, 'pointerCompression': 0, 'sandbox': 0, 'macosDeploymentTarget': '13.5'}
    for key, value in expected.items():
        if type(record[key]) is not type(value) or record[key] != value:
            raise ValueError('collection receipt mismatch: ' + key)
    for key, path in SOURCES.items():
        if record[key] != digest(root / path):
            raise ValueError('collection source identity mismatch: ' + key)
    if record['binarySha256'] != digest(binary) or not sha_field(record['nodeExecutableSha256']):
        raise ValueError('collection binary/runtime hash mismatch')
    if not isinstance(record['scope'], str) or not record['scope'] or not isinstance(record['compilerVersion'], str) or not record['compilerVersion'].strip():
        raise ValueError('collection compiler/scope metadata missing')
    command = record['command']
    if not isinstance(command, list) or not command or not all(isinstance(arg, str) for arg in command) or not Path(command[0]).is_absolute():
        raise ValueError('collection compiler command missing')
    if not isinstance(record['sdkPath'], str) or not Path(record['sdkPath']).is_absolute() or '-isysroot' not in command or command[command.index('-isysroot') + 1:command.index('-isysroot') + 2] != [record['sdkPath']]:
        raise ValueError('collection SDK identity mismatch')
    if '-mmacosx-version-min=13.5' not in command:
        raise ValueError('collection compiler deployment target missing')
    headers = record['headerSha256']
    if not isinstance(headers, dict) or set(headers) != HEADERS or not all(sha_field(value) for value in headers.values()):
        raise ValueError('collection header identity mismatch')
    controls = record['controls']
    if not isinstance(controls, dict) or set(controls) != {'immutableExports', 'actualNativeWrapper', 'ordinaryObjectRejected'} or any(value is not True for value in controls.values()):
        raise ValueError('collection native controls incomplete')
    return record


def check(root):
    plan = read_plan(root)
    return {'scope': 'complete qualified inventory; darwin-arm64 only',
            'records': [check_files(root, plan, artifact_map(owned_directory(root, 'native-collections')))]}


def bundle(artifacts, root):
    plan = read_plan(root)
    files = artifact_map(artifacts, True)
    check_files(root, plan, files)
    destination = owned_directory(root, 'native-collections')
    if artifact_map(destination):
        raise ValueError('collection package already has payloads; refusing replacement')
    for name in sorted(files):
        shutil.copyfile(files[name], destination / name)
    return check(root)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('command', choices=('plan', 'check', 'bundle'))
    parser.add_argument('--root', type=Path, default=REPO)
    parser.add_argument('--artifacts', type=Path)
    args = parser.parse_args()
    if args.command == 'plan':
        result = read_plan(args.root)
    elif args.command == 'check':
        result = check(args.root)
    else:
        if args.artifacts is None:
            parser.error('bundle requires --artifacts')
        result = bundle(args.artifacts, args.root)
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
