#!/usr/bin/env python3
"""Generate a reviewed tiny-skia derivative; pending review fails closed.

No --update-pins mode: review identities are explicit source changes.
"""

import argparse
import hashlib
import io
import json
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.request
from pathlib import Path

CRATE = Path(__file__).resolve().parents[1]
PINS_PATH = CRATE / "pins.json"
DEFAULT_OUTPUT = CRATE / "crate"
DOWNLOAD_DIR = CRATE / ".download"
CARGO_CACHE = Path.home() / ".cargo" / "registry" / "cache"

REMOVED = ["Cargo.toml.orig", "Cargo.lock", ".cargo_vcs_info.json"]


class GenerationError(Exception):
    pass


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def load_pins():
    return json.loads(PINS_PATH.read_text())


def archive_bytes(pins, download):
    """The pinned upstream .crate: Cargo's registry cache, else the download dir,
    else (with ``download``) static.crates.io."""
    name = pins["input"]["archive"]
    candidates = sorted(CARGO_CACHE.glob(f"*/{name}")) + [DOWNLOAD_DIR / name]
    for path in candidates:
        if path.is_file():
            return verified(path.read_bytes(), pins)
    if not download:
        raise GenerationError(f"{name} is not in Cargo's cache; pass --download")
    with urllib.request.urlopen(pins["input"]["url"], timeout=60) as response:
        data = response.read()
    verified(data, pins)
    DOWNLOAD_DIR.mkdir(exist_ok=True)
    (DOWNLOAD_DIR / name).write_bytes(data)
    return data


def verified(data, pins):
    actual = sha256(data)
    if actual != pins["input"]["archive_sha256"]:
        raise GenerationError(f"upstream archive sha256 {actual} != pinned {pins['input']['archive_sha256']}")
    return data


def extract(data, pins, into):
    prefix = f"{pins['upstream']['package']}-{pins['upstream']['version']}/"
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        for member in archive.getmembers():
            if not member.name.startswith(prefix) or ".." in Path(member.name).parts:
                raise GenerationError(f"unexpected archive entry {member.name}")
            if not (member.isfile() or member.isdir()):
                raise GenerationError(f"unexpected archive entry type {member.name}")
        archive.extractall(into, filter="data")
    return Path(into) / prefix.rstrip("/")


def reviewed(pins):
    """No source can be emitted before exact patch and tree identities are reviewed."""
    if (pins["package"], pins["library"], pins["upstream"]["package"],
        pins["upstream"]["version"], pins["upstream"]["license"]) != (
        "turbo-dom-tiny-skia", "tiny_skia", "tiny-skia", "0.11.4", "BSD-3-Clause"
    ):
        raise GenerationError("unexpected derivative or upstream identity/license")
    # The fork can receive its own patch releases without changing the DOM release.
    number = r"(?:0|[1-9][0-9]*)"
    if not re.fullmatch(rf"{number}\.{number}\.{number}", pins["version"]):
        raise GenerationError("invalid independently pinned derivative version")
    review = pins.get("review", {})
    if review.get("status") != "accepted" or not review.get("patches"):
        raise GenerationError("canonical-window prototype/patch review is pending")
    digests = [pins.get("generated", {}).get("tree_sha256")]
    digests += [item.get("sha256") for item in review["patches"]]
    if any(not isinstance(value, str) or not re.fullmatch(r"[0-9a-f]{64}", value) for value in digests):
        raise GenerationError("reviewed patch and generated-tree SHA-256 pins are required")
    for item in review["patches"]:
        name = item["file"]
        if Path(name).name != name:
            raise GenerationError("patch name must be a basename")
        path = CRATE / "patches" / name
        if not path.is_file() or sha256(path.read_bytes()) != item["sha256"]:
            raise GenerationError(f"patch identity mismatch: {name}")


def manifest(text, pins):
    """Keep upstream features/dependencies/license; give the derivative its own identity."""
    replacements = [
        ('name = "tiny-skia"\nversion = "0.11.4"\n',
         f'name = "{pins["package"]}"\nversion = "{pins["version"]}"\n'),
        ('description = "A tiny Skia subset ported to Rust."\n',
         f'description = "{pins["description"]}"\n'),
        ('repository = "https://github.com/RazrFalcon/tiny-skia"\n',
         f'repository = "{pins["repository"]}"\n'),
        ('documentation = "https://docs.rs/tiny-skia/"\n',
         ''),
    ]
    for old, new in replacements:
        if text.count(old) != 1:
            raise GenerationError(f"manifest: expected exactly one {old.strip()!r}")
        text = text.replace(old, new)
    if "[lib]" in text or "[workspace]" in text:
        raise GenerationError("unexpected upstream lib/workspace table")
    return text + '\n[lib]\nname = "tiny_skia"\n\n[workspace]\n'


def transform(root, pins):
    for item in pins["review"]["patches"]:
        subprocess.run(
            ["git", "apply", "--whitespace=nowarn", str(CRATE / "patches" / item["file"])],
            cwd=root, check=True,
        )
    if not (root / "LICENSE").is_file():
        raise GenerationError("upstream BSD license is missing")
    for name in REMOVED:
        (root / name).unlink(missing_ok=True)
    # Platform text-mode translation must never change the reviewed LF bytes.
    cargo = root / "Cargo.toml"
    cargo.write_bytes(manifest(cargo.read_bytes().decode("utf-8"), pins).encode("utf-8"))
    provenance = (
        "# turbo-dom tiny-skia derivative\n\n"
        "Derived from tiny-skia 0.11.4, BSD-3-Clause. Upstream LICENSE and source notices are preserved.\n"
        "Canonical-window changes are maintained by turbo-dom, not the upstream authors.\n"
        + "Upstream archive SHA-256: " + pins["input"]["archive_sha256"] + "\n"
        + "Reviewed patches: " + json.dumps(pins["review"]["patches"], sort_keys=True) + "\n"
    )
    (root / "TURBO-DOM-DERIVATIVE.md").write_bytes(provenance.encode("utf-8"))


def tree_sha256(root):
    digest = hashlib.sha256()
    # Path ordering is case-insensitive on Windows; the reviewed digest uses POSIX names.
    for path in sorted(root.rglob("*"), key=lambda path: path.relative_to(root).as_posix()):
        relative = path.relative_to(root).as_posix()
        if relative == "target" or relative.startswith("target/") or relative == "Cargo.lock":
            continue
        if path.is_symlink():
            raise GenerationError(f"generated source contains a symlink: {relative}")
        if not path.is_file():
            continue
        digest.update(relative.encode() + b"\0" + path.read_bytes() + b"\0")
    return digest.hexdigest()


def verify_installed(output, pins):
    """Check the consumed source, allowing only Cargo build products outside its pin."""
    if not output.is_dir() or output.is_symlink():
        raise GenerationError(f"installed generated source is missing or linked: {output}")
    actual = tree_sha256(output)
    expected = pins["generated"]["tree_sha256"]
    if actual != expected:
        raise GenerationError(f"installed tree sha256 {actual} != pinned {expected}")


def generate(download):
    pins = load_pins()
    reviewed(pins)
    work = Path(tempfile.mkdtemp(prefix="turbo-dom-tiny-skia-"))
    try:
        root = extract(archive_bytes(pins, download), pins, work)
        transform(root, pins)
        return pins, work, root
    except BaseException:
        shutil.rmtree(work, ignore_errors=True)
        raise


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--download", action="store_true")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--write", action="store_true")
    mode.add_argument("--check", action="store_true")
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT)
    args = parser.parse_args(argv)
    pins, work, root = generate(args.download)
    try:
        tree = tree_sha256(root)
        if tree != pins["generated"]["tree_sha256"]:
            raise GenerationError(f"generated tree sha256 {tree} != pinned {pins['generated']['tree_sha256']}")
        if args.write:
            shutil.rmtree(args.output, ignore_errors=True)
            shutil.copytree(root, args.output)
            print(f"wrote {pins['package']} {pins['version']} to {args.output} (tree {tree[:12]})")
        else:
            verify_installed(args.output, pins)
            print(f"{pins['package']} {pins['version']} installed source reproduces (tree {tree[:12]})")
    finally:
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    try:
        main()
    except GenerationError as error:
        sys.exit(f"generate.py: {error}")
