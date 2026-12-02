#!/usr/bin/env python3
"""Check an x64 SDK built with Ubuntu 22.04 headers before consumer link gates.

This archive check does not prove a glibc ceiling. Real linked executables must
also pass check-glibc-ceiling.sh and execute on the baseline host.
"""
import argparse
import hashlib
import json
import platform
import re
import shlex
import subprocess
from pathlib import Path


def require_baseline(release, arch, libc):
    if (release.get('ID'), release.get('VERSION_ID'), arch, libc.strip()) != (
            'ubuntu', '22.04', 'x86_64', 'glibc 2.35'):
        raise ValueError('SDK recovery requires native x64 Ubuntu 22.04 / glibc 2.35')


def require_gn_args(text):
    fields = {}
    for line in text.splitlines():
        match = re.fullmatch(r'\s*(\w+)\s*=\s*(.*?)\s*(?:#.*)?', line)
        if match:
            name, value = match.groups()
            if name in fields:
                raise ValueError('duplicate GN argument: ' + name)
            fields[name] = value
    if fields.get('use_sysroot') != 'false' or fields.get('target_cpu') != '"x64"':
        raise ValueError('SDK must explicitly use native x64 host headers')
    if any(fields.get(name, '""') != '""' for name in ('sysroot', 'target_sysroot')):
        raise ValueError('SDK must not override the baseline header root')


def require_symbols(text):
    undefined = [line.split()[0] for line in text.splitlines()
                 if re.search(r'\s[Uwv]\s*$', line) and line.split()]
    if not undefined:
        raise ValueError('archive has no auditable undefined symbols')
    forbidden = sorted({symbol for symbol in undefined if '__isoc23_' in symbol})
    if forbidden:
        raise ValueError('archive requires newer C23 libc entry points: ' + ', '.join(forbidden))


def require_archive(path):
    if path.is_symlink() or not path.is_file() or path.stat().st_size == 0:
        raise ValueError('SDK archive must be nonempty and regular')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--archive', type=Path, required=True)
    parser.add_argument('--gn-args', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    require_archive(args.archive)
    release = dict(shlex.split(line, comments=True)[0].split('=', 1)
                   for line in Path('/etc/os-release').read_text().splitlines()
                   if line.strip() and not line.startswith('#'))
    libc = subprocess.check_output(['getconf', 'GNU_LIBC_VERSION'], text=True).strip()
    require_baseline(release, platform.machine(), libc)
    gn = args.gn_args.read_text()
    require_gn_args(gn)
    symbols = subprocess.check_output(['nm', '--undefined-only', '--format=posix', str(args.archive)],
                                      text=True, stderr=subprocess.PIPE)
    require_symbols(symbols)
    args.out.mkdir(parents=True, exist_ok=False)
    (args.out / 'undefined-symbols.txt').write_text(symbols)
    with args.archive.open('rb') as stream:
        digest = hashlib.file_digest(stream, 'sha256').hexdigest()
    receipt = {'archiveSha256': digest, 'gnArgsSha256': hashlib.sha256(gn.encode()).hexdigest(),
               'os': release, 'libc': libc, 'arch': platform.machine(),
               'undefinedSymbolsSha256': hashlib.sha256(symbols.encode()).hexdigest(),
               'archiveC23CheckPassed': True, 'linkedConsumerAbiProven': False,
               'published': False}
    (args.out / 'receipt.json').write_text(json.dumps(receipt, indent=2) + '\n')
    print(json.dumps(receipt))


if __name__ == '__main__':
    main()
