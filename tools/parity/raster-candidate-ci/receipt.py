#!/usr/bin/env python3
"""Record a partial candidate's exact checked-out graph and compiler tools."""
import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import subprocess


def command(*args):
    return subprocess.check_output(args, text=True).strip()


def receipt():
    source = command('git', 'rev-parse', 'HEAD')
    expected = os.environ['EXPECTED_SOURCE_SHA']
    if source != expected:
        raise ValueError('checkout does not match the dispatched source SHA')
    if command('git', 'status', '--porcelain', '--untracked-files=no'):
        raise ValueError('tracked source differs from the dispatched graph')
    inventory = command('git', 'ls-tree', '-r', 'HEAD', '--', 'Cargo.toml',
                        'Cargo.lock', 'crates/turbo-dom-raster', 'crates/turbo-dom-layout')
    return {'schema': 1, 'scope': 'partial-raster-candidate',
            'fullCiAcceptanceEstablished': False, 'published': False,
            'recordedAt': datetime.now(timezone.utc).isoformat(),
            'sourceCommit': source, 'coverageScope': os.environ['COVERAGE_SCOPE'],
            'sourceTreeInventorySha256': hashlib.sha256(inventory.encode()).hexdigest(),
            'sourceTreeInventory': inventory.splitlines(),
            'runnerOs': os.environ.get('RUNNER_OS'),
            'runnerArch': os.environ.get('RUNNER_ARCH'),
            'runId': os.environ.get('GITHUB_RUN_ID'),
            'rustc': command('rustc', '--version', '--verbose'),
            'cargo': command('cargo', '--version'),
            'tarpaulin': command('cargo', 'tarpaulin', '--version')}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    data = receipt()
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(data, indent=2) + '\n')
    print(json.dumps({key: data[key] for key in
                      ('scope', 'sourceCommit', 'coverageScope',
                       'fullCiAcceptanceEstablished')}))


if __name__ == '__main__':
    main()
