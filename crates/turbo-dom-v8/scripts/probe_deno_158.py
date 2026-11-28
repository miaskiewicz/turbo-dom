#!/usr/bin/env python3
"""Prepare an isolated Deno 0.412 compatibility probe for the Chrome 158 fork.

This changes one facade dependency requirement in a checksum-pinned published
crate. It does not edit turbo-surf or claim its runtime accepts the new V8.
"""

import argparse
import hashlib
import json
import tarfile
from pathlib import Path, PurePosixPath

ROOT = Path(__file__).resolve().parents[1]
ARCHIVE_SHA256 = "babfa55d13caf3b4d7ac1830c64180e26ae1c8465343a2645616367f5d76e810"
FACADE = "turbo-surf-deno-v8-0.4.1"
OLD = '[dependencies.rusty_v8]\nversion = "~150.4"'
NEW = '[dependencies.rusty_v8]\nversion = "~158.0"'


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def prepare(archive, output):
    data = archive.read_bytes()
    if sha256(data) != ARCHIVE_SHA256:
        raise ValueError("Deno facade crate archive differs from Surf lockfile pin")
    facade = output / "facade"
    probe = output / "probe"
    if facade.exists() or probe.exists():
        raise ValueError("probe output already exists; choose a fresh directory")
    facade.mkdir(parents=True)
    with tarfile.open(archive, "r:gz") as package:
        for member in package:
            path = PurePosixPath(member.name)
            if path.is_absolute() or ".." in path.parts or path.parts[0] != FACADE:
                raise ValueError(f"unsafe facade archive path: {member.name}")
            if member.isdir():
                continue
            if not member.isfile():
                raise ValueError(f"unsupported facade archive member: {member.name}")
            relative = PurePosixPath(*path.parts[1:])
            destination = facade / str(relative)
            destination.parent.mkdir(parents=True, exist_ok=True)
            destination.write_bytes(package.extractfile(member).read())
    manifest = facade / "Cargo.toml"
    source = manifest.read_text()
    if source.count(OLD) != 1:
        raise ValueError("facade dependency layout changed")
    manifest.write_text(source.replace(OLD, NEW, 1))
    probe.joinpath("src").mkdir(parents=True)
    probe.joinpath("src", "lib.rs").write_text(
        "pub use deno_core as core;\npub use serde_v8 as serde;\n"
    )
    probe.joinpath("Cargo.toml").write_text(
        '[package]\nname = "turbo-dom-deno-158-probe"\nversion = "0.0.0"\n'
        'edition = "2024"\n\n[workspace]\n\n'
        '[dependencies]\n'
        'deno_core = { package = "turbo-surf-deno-core", version = "=0.412.5" }\n'
        'serde_v8 = { package = "turbo-surf-serde-v8", version = "=0.321.1" }\n\n'
        '[patch.crates-io]\n'
        'turbo-surf-deno-v8 = { path = "../facade" }\n'
        f'turbo-dom-v8 = {{ path = "{(ROOT / "crate").resolve()}" }}\n'
    )
    output.joinpath("PROVENANCE.json").write_text(json.dumps({
        "published_facade": FACADE,
        "published_archive_sha256": ARCHIVE_SHA256,
        "only_manifest_change": {"from": OLD, "to": NEW},
        "patched_manifest_sha256": sha256(manifest.read_bytes()),
        "probe_dependencies": ["turbo-surf-deno-core =0.412.5", "turbo-surf-serde-v8 =0.321.1"],
    }, indent=2) + "\n")
    print(probe)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", type=Path, required=True)
    parser.add_argument("--output", type=Path, default=ROOT / ".download" / "deno-158-probe")
    args = parser.parse_args()
    prepare(args.archive, args.output)


if __name__ == "__main__":
    main()
