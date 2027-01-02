#!/usr/bin/env python3
"""Prepare generated Cargo path dependencies; never select a V8 SDK implicitly.

Run before clean workspace Cargo resolution, including npm/native/wasm wrappers.
--download allows checksum-pinned source archives only. V8 SDK provenance and its
fail-closed build policy remain the responsibility of existing V8 tooling.
"""
import argparse
import hashlib
import json
import os
import subprocess
import sys
from pathlib import Path
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
GENERATORS = ("crates/turbo-dom-v8/scripts/generate_158.py",
              "crates/turbo-dom-tiny-skia/scripts/generate.py")


def taffy_archive(download):
    directory = ROOT / "crates/turbo-dom-taffy"
    pins = json.loads((directory / "pins.json").read_text())
    override = os.environ.get("TAFFY_ARCHIVE")
    archive = Path(override) if override else directory / ".download" / pins["input"]["archive"]
    if archive.is_file():
        data = archive.read_bytes()
    else:
        if override or not download:
            raise RuntimeError("pinned Taffy source is missing; provide TAFFY_ARCHIVE or --download")
        with urllib.request.urlopen(pins["input"]["url"], timeout=60) as response:
            data = response.read(16 * 1024 * 1024 + 1)
    if hashlib.sha256(data).hexdigest() != pins["input"]["archive_sha256"]:
        raise RuntimeError("Taffy source archive checksum mismatch")
    if not archive.exists():
        archive.parent.mkdir(parents=True, exist_ok=True)
        with archive.open("xb") as output:
            output.write(data)
    return archive


def prepare_taffy(download, runner):
    directory = ROOT / "crates/turbo-dom-taffy"
    archive = taffy_archive(download)
    output = directory / "crate"
    mode = "--check" if output.exists() else "--write"
    runner([sys.executable, str(directory / "scripts/generate.py"),
            "--archive", str(archive), "--output", str(output), mode],
           cwd=ROOT, check=True)


def prepare(download=False, runner=subprocess.run):
    for generator in GENERATORS:
        runner([sys.executable, str(ROOT / generator), *(["--download"] if download else []), "--write"],
               cwd=ROOT, check=True)
    prepare_taffy(download, runner)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--download", action="store_true")
    args = parser.parse_args()
    prepare(args.download)


if __name__ == "__main__":
    main()
