#!/usr/bin/env python3
"""Preserve freshly built CI SDK bytes as candidates, never as reviewed pins."""
import argparse
import hashlib
import json
import os
import shutil
import subprocess
from pathlib import Path


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def create(output, archive, binding, gn_out, pins_path, commit, target, variant, expected):
    if output.exists():
        raise ValueError("candidate output must not exist")
    inputs = {archive.name: archive, "src_binding.rs": binding,
              "args.gn": gn_out / "args.gn", "pins-158.json": pins_path}
    native = gn_out.parent.parent / "native-toolchain-158.json"
    if native.is_file():
        inputs[native.name] = native
    for name, path in inputs.items():
        if path.is_symlink() or not path.is_file() or not path.stat().st_size:
            raise ValueError(f"missing or nonregular candidate input: {name}")
    hashes = {name: digest(path) for name, path in inputs.items()}
    if (hashes[archive.name], hashes["src_binding.rs"]) != expected:
        raise ValueError("candidate SDK differs from source-build output hashes")
    output.mkdir(parents=True)
    for name, path in inputs.items():
        shutil.copyfile(path, output / name)
        if digest(output / name) != hashes[name]:
            raise ValueError("candidate copy changed: " + name)
    manifest = {"schema": 1, "status": "candidate",
                "runtimeAcceptanceEstablished": False, "published": False,
                "repositoryCommit": commit, "target": target, "variant": variant,
                "sourceIdentity": json.loads(pins_path.read_text()),
                "filesSha256": hashes}
    (output / "candidate.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    return manifest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--gn-out", type=Path, required=True)
    parser.add_argument("--target", required=True)
    parser.add_argument("--variant", choices=("default", "simdutf"), required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[3]
    commit = subprocess.check_output(["git", "-C", str(root), "rev-parse", "HEAD"], text=True).strip()
    create(args.out, Path(os.environ["RUSTY_V8_ARCHIVE"]),
           Path(os.environ["RUSTY_V8_SRC_BINDING_PATH"]), args.gn_out,
           root / "crates/turbo-dom-v8/pins-158.json", commit, args.target, args.variant,
           (os.environ["RUSTY_V8_ARCHIVE_SHA256"], os.environ["RUSTY_V8_SRC_BINDING_SHA256"]))


if __name__ == "__main__":
    main()
