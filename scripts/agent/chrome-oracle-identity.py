#!/usr/bin/env python3
"""Record and verify the identity of an explicitly selected Chrome oracle.

This intentionally does not fetch a mutable channel endpoint or overwrite a control.
Select the stable binary from the official release metadata first, then pass its
exact version and executable here. The receipt can accompany any parity capture.
"""

import argparse
import hashlib
import json
import pathlib
import subprocess
import sys
from datetime import datetime, timezone


def sha256(path):
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--chrome", required=True, type=pathlib.Path)
    parser.add_argument("--version", required=True, help="Exact approved Stable version")
    parser.add_argument("--platform", required=True, help="For example mac-arm64")
    parser.add_argument("--source-url", required=True, help="Official immutable binary URL")
    parser.add_argument("--archive", type=pathlib.Path)
    parser.add_argument("--out", required=True, type=pathlib.Path)
    args = parser.parse_args()

    chrome = args.chrome.resolve(strict=True)
    version_output = subprocess.check_output([str(chrome), "--version"], text=True).strip()
    if version_output != f"Google Chrome for Testing {args.version}":
        parser.error(f"unexpected browser identity: {version_output!r}")
    receipt = {
        "recorded_at_utc": datetime.now(timezone.utc).isoformat(),
        "channel": "Stable",
        "platform": args.platform,
        "version": args.version,
        "version_output": version_output,
        "source_url": args.source_url,
        "executable": str(chrome),
        "executable_sha256": sha256(chrome),
    }
    if args.archive:
        archive = args.archive.resolve(strict=True)
        receipt["archive"] = str(archive)
        receipt["archive_sha256"] = sha256(archive)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")
    print(args.out)


if __name__ == "__main__":
    sys.exit(main())
