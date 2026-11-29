#!/usr/bin/env python3
"""Run the unchanged CI coverage gates with a frozen Linux ARM64 source snapshot."""
import argparse
import datetime
import hashlib
import json
import os
import re
from pathlib import Path
import shlex
import stat
import shutil
import subprocess
import sys
import tomllib
import uuid

IMAGE = 'sha256:a60de6eae2f58c30566e280b085f6c6d1d33b856979ebb714802e38255ad4149'
TOOL_HASHES = {
    'cargo-tarpaulin': 'b3ef9f980dc18b26f4aa89c5b28965932f4a1c03d41e81736dee03698896f446',
    'rustup-state/rustup/toolchains/1.98.0-aarch64-unknown-linux-gnu/bin/rustc': '9d7a5b460112fc7290514b05cc30aea07b0a1430598a26594aa9755ebdba6001',
    'rustup-state/rustup/toolchains/1.98.0-aarch64-unknown-linux-gnu/bin/cargo': 'beb7ae112dfb7f19f6b0fc23f561e81680220478b261eec9cb9bc7b7e2e03317',
    'rustup-state/rustup/toolchains/1.98.0-aarch64-unknown-linux-gnu/lib/rustlib/aarch64-unknown-linux-gnu/bin/llvm-cov': '1dc4a7e1fb0fd76f5810ee388834eb11e3944ed4bfae0027c398893942ccf665',
    'rustup-state/rustup/toolchains/1.98.0-aarch64-unknown-linux-gnu/lib/rustlib/aarch64-unknown-linux-gnu/bin/llvm-profdata': '09292b99081600817373526eb0ec26fa3452d648767c75ec116f861ccf697657',
}
MODES = {
    'turbo-dom': ('turbo-dom', None, '100', '600'),
    'turbo-dom-computed-style-grammar': ('turbo-dom', 'computed-style-grammar', '100', '600'),
    'browser-env': ('turbo-dom-browser-env', 'host-internals,test-support', '97.6', '2400'),
}


def digest(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def manifest(root, ignore_target=False):
    result = {}
    for directory, dirs, files in os.walk(root, followlinks=False):
        if ignore_target and Path(directory) == root and 'target' in dirs:
            dirs.remove('target')
        dirs.sort(); files.sort()
        for name in dirs + files:
            p = Path(directory) / name
            key = p.relative_to(root).as_posix()
            if p.is_symlink():
                result[key] = {'symlink': os.readlink(p)}
            elif p.is_file():
                result[key] = {'sha256': digest(p), 'executable': bool(p.stat().st_mode & 0o111)}
    return result


def frozen_manifest(snapshot):
    path = snapshot / 'source-manifest.json'
    data = path.read_bytes()
    expected = json.loads(data)
    if not expected:
        raise ValueError('source manifest is empty')
    return expected, hashlib.sha256(data).hexdigest()


def require_real_target(source):
    target = source / 'target'
    if not stat.S_ISDIR(target.lstat().st_mode):
        raise ValueError('root target must remain a real directory')


def verify(snapshot, tools, sdk):
    source = snapshot / 'source'
    expected = json.loads((snapshot / 'source-manifest.json').read_text())
    if not expected or manifest(source) != expected:
        raise ValueError('source manifest mismatch or empty')
    for name, wanted in TOOL_HASHES.items():
        if digest(tools / name) != wanted:
            raise ValueError(f'tool hash mismatch: {name}')
    pins = json.loads((source / 'crates/turbo-dom-v8/pins-158.json').read_text())['sdk_linux_arm64']
    if pins['archive_sha256'] != '773d3cf48c615ca0ce48a1154cc245fb037993b6a85e335a92e2e11e15c55946' or pins['src_binding_sha256'] != 'b8155c3f25a1d6ff3dc8f4625db5872f21240bd38552143db0072615d7a5a149':
        raise ValueError('SDK pin differs from reviewed Linux ARM64 pair')
    paths = {'archive': (sdk / 'cargo-target/release/gn_out/obj/librusty_v8.a', pins['archive_sha256']),
             'binding': (sdk / 'cargo-target/release/gn_out/src_binding.rs', pins['src_binding_sha256'])}
    for label, (path, wanted) in paths.items():
        if digest(path) != wanted:
            raise ValueError(f'SDK {label} hash mismatch')
    if (snapshot / 'image-id.txt').read_text().strip() != IMAGE:
        raise ValueError('unexpected image identity')
    return {label: wanted for label, (_, wanted) in paths.items()}


REGISTRY_SOURCE = 'registry+https://github.com/rust-lang/crates.io-index'
REGISTRY_DIR = 'index.crates.io-1949cf8c6b5b557f'


def reject_symlinks(path):
    path = path.absolute()
    for ancestor in (path, *path.parents):
        if ancestor.is_symlink():
            raise ValueError(f'symlink in cache path: {ancestor}')


def safe_index_manifest(path):
    reject_symlinks(path)
    if not path.is_dir():
        raise ValueError('registry index is missing')
    for directory, dirs, files in os.walk(path, followlinks=False):
        for name in dirs + files:
            item = Path(directory) / name
            if item.is_symlink() or not (item.is_file() or item.is_dir()):
                raise ValueError(f'unsupported registry index entry: {item}')
    result = manifest(path)
    if not result or 'config.json' not in result:
        raise ValueError('registry index is empty or missing config.json')
    return result


def verify_cache(lock, cache):
    for name in ('config', 'config.toml'):
        if os.path.lexists(cache / name):
            raise ValueError('Cargo home configuration is unsupported')
    packages = tomllib.loads(lock.read_text())['package']
    registry = cache / 'registry/cache' / REGISTRY_DIR
    reject_symlinks(registry)
    result = []
    for package in packages:
        source = package.get('source')
        if source is None:
            continue
        if source != REGISTRY_SOURCE:
            raise ValueError(f'unsupported lockfile source: {source}')
        name, version = package['name'], package['version']
        if not re.fullmatch(r'[A-Za-z0-9_-]+', name) or not re.fullmatch(r'[A-Za-z0-9.+_-]+', version):
            raise ValueError('invalid archive name')
        archive = registry / (name + '-' + version + '.crate')
        reject_symlinks(archive)
        if digest(archive) != package['checksum']:
            raise ValueError(f'cache checksum mismatch: {archive.name}')
        result.append((archive, package['checksum']))
    return result


def make_cache(lock, source, destination):
    archives = verify_cache(lock, source)
    index = source / 'registry/index' / REGISTRY_DIR
    expected_index = safe_index_manifest(index)
    target_index = destination / 'registry/index' / REGISTRY_DIR
    target_archives = destination / 'registry/cache' / REGISTRY_DIR
    target_archives.mkdir(parents=True)
    shutil.copytree(index, target_index, symlinks=False)
    if safe_index_manifest(index) != expected_index or safe_index_manifest(target_index) != expected_index:
        raise ValueError('copied index manifest differs')
    for archive, checksum in archives:
        target = target_archives / archive.name
        shutil.copyfile(archive, target)
        if digest(target) != checksum:
            raise ValueError(f'copied archive checksum mismatch: {archive.name}')
    return expected_index


def command(mode, run, tools, sdk, hashes):
    package, features, floor, timeout = MODES[mode]
    coverage = ['cargo', 'tarpaulin', '--offline', '--locked', '--jobs', '1', '--engine', 'llvm', '-p', package]
    if features:
        coverage += ['--features', features]
    coverage += ['--include-files', f'crates/{package}/src/*', '--timeout', timeout, '--out', 'Json', '--out', 'Stdout', '--output-dir', '/out', '--fail-under', floor]
    name = 'turbo-coverage-' + uuid.uuid4().hex
    cmd = ['docker', 'run', '--name', name, '--network', 'none', '--cpus=1']
    for host, dest, readonly in [(run / 'source', '/work', False), (run / 'cache', '/cache', False), (run / 'target', '/target', False), (run / 'output', '/out', False), (tools, '/coverage-tools', True), (sdk, '/sdk', True)]:
        cmd += ['--mount', f'type=bind,src={host},dst={dest}' + (',readonly' if readonly else '')]
    env = {'CARGO_HOME': '/cache', 'CARGO_TARGET_DIR': '/target', 'CARGO_BUILD_JOBS': '1', 'CARGO_NET_OFFLINE': 'true', 'RUSTUP_HOME': '/coverage-tools/rustup-state/rustup', 'RUSTUP_TOOLCHAIN': '1.98.0', 'LIBCLANG_PATH': '/usr/lib/llvm-24/lib', 'RUSTY_V8_ARCHIVE': '/sdk/cargo-target/release/gn_out/obj/librusty_v8.a', 'RUSTY_V8_ARCHIVE_SHA256': hashes['archive'], 'RUSTY_V8_SRC_BINDING_PATH': '/sdk/cargo-target/release/gn_out/src_binding.rs', 'RUSTY_V8_SRC_BINDING_SHA256': hashes['binding'], 'TZ': 'UTC', 'LANG': 'C', 'PATH': '/usr/local/cargo/bin:/coverage-tools:/usr/bin:/bin'}
    env['HOME'] = '/cache/home'
    preflight = "cargo +1.98.0 --version | grep -E '^cargo 1[.]98[.]0([ (]|$)' || exit 1; exec " + shlex.join(coverage)
    invocation = ['/usr/bin/env', '-i'] + [f'{key}={value}' for key, value in env.items()] + ['/bin/sh', '-c', preflight]
    guard = '[ ! -e /.cargo/config ] && [ ! -L /.cargo/config ] && [ ! -e /.cargo/config.toml ] && [ ! -L /.cargo/config.toml ] || exit 1; exec '
    return name, cmd + ['-w', '/work', '--entrypoint', '/bin/sh', IMAGE, '-c', guard + shlex.join(invocation)]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--mode', choices=MODES, required=True)
    for name in ('snapshot', 'tools', 'sdk', 'cache', 'out'):
        parser.add_argument('--' + name, type=Path, required=True)
    args = parser.parse_args()
    snapshot, tools, sdk, cache, run = (getattr(args, n).resolve() for n in ('snapshot', 'tools', 'sdk', 'cache', 'out'))
    if any(run == p or run.is_relative_to(p) or p.is_relative_to(run) for p in (snapshot, tools, sdk, cache)):
        raise ValueError('output must be separate from snapshot, tools, and SDK')
    if run.exists():
        raise ValueError('output already exists; use a fresh path')
    expected_manifest, manifest_hash = frozen_manifest(snapshot)
    if os.path.lexists(snapshot / 'source/target'):
        raise ValueError('frozen source must not contain root target')
    for config in (snapshot / 'source/.cargo/config', snapshot / 'source/.cargo/config.toml'):
        if os.path.lexists(config):
            raise ValueError('workspace Cargo configuration is unsupported')
    hashes = verify(snapshot, tools, sdk)
    if digest(snapshot / 'source-manifest.json') != manifest_hash:
        raise ValueError('source manifest changed during verification')
    verify_cache(snapshot / 'source/Cargo.lock', cache)
    platform = subprocess.check_output(['docker', 'image', 'inspect', '--format', '{{.Os}}/{{.Architecture}}', IMAGE], text=True).strip()
    if platform != 'linux/arm64':
        raise ValueError(f'unexpected image platform: {platform}')
    run.mkdir(parents=False, exist_ok=False)
    # All artifacts belong to this attempt; failures leave its source and logs intact.
    shutil.copytree(snapshot / 'source', run / 'source', symlinks=True)
    index_manifest = make_cache(snapshot / 'source/Cargo.lock', cache, run / 'cache')
    (run / 'cache/home').mkdir()
    (run / 'index-manifest.json').write_text(json.dumps(index_manifest, sort_keys=True, indent=2) + '\n')
    (run / 'target').mkdir(); (run / 'output').mkdir()
    if manifest(run / 'source') != expected_manifest:
        raise ValueError('copied source manifest mismatch')
    (run / 'source/target').mkdir(exist_ok=False)
    require_real_target(run / 'source')
    name, cmd = command(args.mode, run, tools, sdk, hashes)
    (run / 'command.sh').write_text(shlex.join(cmd) + '\n')
    (run / 'identity.json').write_text(json.dumps({'snapshot': str(snapshot), 'source_commit': (snapshot / 'source-commit.txt').read_text().strip(), 'source_manifest_sha256': manifest_hash, 'sdk': hashes, 'cache': str(cache), 'lock_sha256': digest(snapshot / 'source/Cargo.lock'), 'image': IMAGE, 'platform': platform, 'tools': TOOL_HASHES, 'mode': args.mode, 'container': name, 'started_utc': datetime.datetime.now(datetime.timezone.utc).isoformat()}, indent=2) + '\n')
    with (run / 'run.log').open('wb') as log:
        result = subprocess.run(cmd, stdout=log, stderr=subprocess.STDOUT, check=False)
    (run / 'exit-code.txt').write_text(str(result.returncode) + '\n')
    if digest(snapshot / 'source-manifest.json') != manifest_hash:
        raise ValueError('source manifest changed during run')
    verify(snapshot, tools, sdk)
    if digest(snapshot / 'source-manifest.json') != manifest_hash:
        raise ValueError('source manifest changed during post-run verification')
    require_real_target(run / 'source')
    if safe_index_manifest(run / 'cache/registry/index' / REGISTRY_DIR) != index_manifest:
        raise ValueError('registry index changed during run')
    verify_cache(snapshot / 'source/Cargo.lock', run / 'cache')
    if manifest(run / 'source', ignore_target=True) != expected_manifest:
        raise ValueError('source changed during run')
    if result.returncode:
        return result.returncode
    if not list((run / 'output').glob('*.json')):
        raise ValueError('successful command produced no JSON coverage report')
    return 0


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        print(f'coverage runner: {error}', file=sys.stderr)
        sys.exit(1)
