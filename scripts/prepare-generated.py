#!/usr/bin/env python3
"""Prepare both generated Cargo path dependencies; never select a V8 SDK implicitly.

Run before clean workspace Cargo resolution, including npm/native/wasm wrappers.
--download allows checksum-pinned source archives only. V8 SDK provenance and its
fail-closed build policy remain the responsibility of existing V8 tooling.
"""
import argparse
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
GENERATORS = ("crates/turbo-dom-v8/scripts/generate_158.py",
              "crates/turbo-dom-tiny-skia/scripts/generate.py")


def prepare(download=False, runner=subprocess.run):
    for generator in GENERATORS:
        runner([sys.executable, str(ROOT / generator), *(["--download"] if download else []), "--write"],
               cwd=ROOT, check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--download", action="store_true")
    args = parser.parse_args()
    prepare(args.download)


if __name__ == "__main__":
    main()
