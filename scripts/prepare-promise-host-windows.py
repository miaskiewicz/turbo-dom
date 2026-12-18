#!/usr/bin/env python3
"""Adapt pinned node-gyp's installed x64 cache to its --nodedir layout.

node-gyp 12.4.0 verifies the downloaded import library with Node's SHASUMS.
Its install command writes x64/node.lib; configure with --nodedir instead
links Release/node.lib. Stage only those already verified bytes, offline.
This CI helper is for the qualified win32-x64-msvc release target only.
"""
import argparse
import hashlib
from pathlib import Path


def stage_import_library(prefix):
    prefix = Path(prefix)
    source = prefix / "x64" / "node.lib"
    data = source.read_bytes()
    if not data:
        raise ValueError(f"Empty verified Node import library: {source}")
    destination = prefix / "Release" / "node.lib"
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_bytes(data)
    return {"source": str(source), "destination": str(destination),
            "sha256": hashlib.sha256(data).hexdigest(), "bytes": len(data)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("prefix", type=Path)
    args = parser.parse_args()
    print(stage_import_library(args.prefix))


if __name__ == "__main__":
    main()
