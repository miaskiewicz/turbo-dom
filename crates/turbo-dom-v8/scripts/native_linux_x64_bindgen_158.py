#!/usr/bin/env python3
"""Fail before GN when x64 Cargo bindgen lacks an explicit compatible libclang."""
import argparse
import json
import os
import re
from pathlib import Path

from native_linux_158 import bindgen_headers, digest, output


def require_x64_elf(path):
    with path.open('rb') as stream:
        header = stream.read(20)
    if len(header) != 20 or header[:6] != b'\x7fELF\x02\x01' or header[18:20] != b'\x3e\x00':
        raise ValueError('not a native x64 ELF tool: ' + str(path))


def configure(source, prefix, llvm, receipt):
    clang, library, bindgen = llvm/'bin/clang', llvm/'lib/libclang.so', prefix/'bin/bindgen'
    expected = {'CLANG_PATH': str(clang), 'LIBCLANG_PATH': str(llvm/'lib')}
    if any(os.environ.get(key) != value for key, value in expected.items()):
        raise ValueError('Cargo bindgen requires explicit matching Clang/libclang paths')
    for path in [clang, library, bindgen]:
        require_x64_elf(path)
    clang_version = output(str(clang), '--version')
    if not re.search(r'\bclang version 21\.1\.', clang_version):
        raise ValueError('x64 recovery requires selected Clang 21.1.x')
    if output(str(bindgen), '--version') != 'bindgen 0.72.0':
        raise ValueError('x64 header preflight requires bindgen 0.72.0')
    resource, headers, smoke = bindgen_headers(source, prefix, llvm, target='x86_64-unknown-linux-gnu')
    expected['RUSTY_V8_BINDGEN_RESOURCE_DIR'] = str(resource)
    if os.environ.get('RUSTY_V8_BINDGEN_RESOURCE_DIR') != str(resource):
        raise ValueError('explicit bindgen resource headers differ from selected Clang')
    files = [clang, library, bindgen, *headers]
    record = {'environment': expected, 'clangVersion': clang_version,
              'headerSmokeSha256': smoke, 'toolSha256': {str(p): digest(p) for p in files},
              'abiCeilingProven': False, 'published': False}
    receipt.parent.mkdir(parents=True, exist_ok=True)
    receipt.write_text(json.dumps(record, indent=2)+'\n')
    return record


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--source', required=True, type=Path)
    p.add_argument('--bindgen-root', required=True, type=Path)
    p.add_argument('--llvm-root', required=True, type=Path)
    p.add_argument('--receipt', required=True, type=Path)
    a=p.parse_args()
    print(json.dumps(configure(a.source,a.bindgen_root,a.llvm_root,a.receipt)))


if __name__=='__main__':main()
