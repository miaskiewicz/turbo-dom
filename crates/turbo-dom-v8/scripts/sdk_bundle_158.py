#!/usr/bin/env python3
"""Prepare or verify a portable, local Chrome 158 SDK directory. Never publishes."""
import argparse
import hashlib
import json
import shutil
from pathlib import Path

import generate_158 as generator

SCHEMA = 1
MATRIX = {(target, variant) for target in (
    "aarch64-apple-darwin", "aarch64-unknown-linux-gnu",
    "x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc")
    for variant in ("default", "simdutf")}
IDENTITY = ("package", "version", "source", "v8", "patches", "generated")


def digest(path):
    result = hashlib.sha256()
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            result.update(block)
    return result.hexdigest()


def identity(pins):
    return {key: pins[key] for key in IDENTITY}


def sdk_pin(pins, target, variant):
    if (target, variant) not in MATRIX:
        raise ValueError("unsupported target/variant")
    matches = [entry for key, entry in pins.items() if key.startswith("sdk_")
               and entry.get("target") == target
               and entry.get("feature", "default") == variant]
    if len(matches) != 1:
        raise ValueError("target/variant has no unique reviewed native SDK pin")
    pin = matches[0]
    if pin.get("runtime_version") != pins["v8"]["version"] + "-rusty":
        raise ValueError("native SDK runtime identity differs")
    for key in ("archive_sha256", "src_binding_sha256"):
        value = pin.get(key, "")
        if len(value) != 64 or any(char not in "0123456789abcdef" for char in value):
            raise ValueError("invalid native SDK digest")
    return pin


def validate_files(archive, binding, pin):
    for path, key in ((archive, "archive_sha256"), (binding, "src_binding_sha256")):
        if path.is_symlink() or not path.is_file() or path.stat().st_size == 0:
            raise ValueError("SDK input must be a nonempty regular file")
        if digest(path) != pin[key]:
            raise ValueError("SDK input digest differs: " + key)


def create(output, archive, binding, target, variant, pins):
    pin = sdk_pin(pins, target, variant)
    validate_files(archive, binding, pin)
    if output.exists():
        raise ValueError("bundle output must not exist")
    output.mkdir(parents=True)
    archive_name = "rusty_v8.lib" if target.endswith("windows-msvc") else "librusty_v8.a"
    shutil.copyfile(archive, output / archive_name)
    shutil.copyfile(binding, output / "src_binding.rs")
    manifest = {"schema": SCHEMA, "identity": identity(pins), "target": target,
                "variant": variant, "archive": archive_name, "binding": "src_binding.rs",
                "archiveSha256": pin["archive_sha256"],
                "bindingSha256": pin["src_binding_sha256"]}
    (output / "sdk.json").write_text(json.dumps(manifest, indent=2) + "\n")
    return verify(output, target, variant, pins)


def verify(bundle, target, variant, pins):
    pin = sdk_pin(pins, target, variant)
    manifest_path = bundle / "sdk.json"
    if bundle.is_symlink() or manifest_path.is_symlink():
        raise ValueError("bundle and manifest must not be symlinks")
    manifest = json.loads(manifest_path.read_text())
    archive_name = "rusty_v8.lib" if target.endswith("windows-msvc") else "librusty_v8.a"
    expected = {"schema": SCHEMA, "identity": identity(pins), "target": target,
                "variant": variant, "archive": archive_name, "binding": "src_binding.rs",
                "archiveSha256": pin["archive_sha256"],
                "bindingSha256": pin["src_binding_sha256"]}
    if manifest != expected:
        raise ValueError("bundle manifest differs from reviewed pins or requested target/variant")
    if {path.name for path in bundle.iterdir()} != {"sdk.json", archive_name, "src_binding.rs"}:
        raise ValueError("unexpected bundle inventory")
    archive, binding = bundle / archive_name, bundle / "src_binding.rs"
    validate_files(archive, binding, pin)
    return {"RUSTY_V8_ARCHIVE": str(archive.resolve()),
            "RUSTY_V8_ARCHIVE_SHA256": pin["archive_sha256"],
            "RUSTY_V8_SRC_BINDING_PATH": str(binding.resolve()),
            "RUSTY_V8_SRC_BINDING_SHA256": pin["src_binding_sha256"]}


def check_matrix(bundles, pins):
    """Require actual verified bytes for every supported pair; not release acceptance."""
    seen = set()
    for bundle in bundles:
        manifest = json.loads((bundle / "sdk.json").read_text())
        pair = manifest["target"], manifest["variant"]
        if pair in seen:
            raise ValueError("duplicate target/variant bundle")
        verify(bundle, *pair, pins)
        seen.add(pair)
    if seen != MATRIX:
        raise ValueError("missing SDK bundles: " + ", ".join(
            target + "/" + variant for target, variant in sorted(MATRIX - seen)))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    create_parser = sub.add_parser("create")
    create_parser.add_argument("--out", required=True, type=Path)
    create_parser.add_argument("--archive", required=True, type=Path)
    create_parser.add_argument("--binding", required=True, type=Path)
    verify_parser = sub.add_parser("verify")
    verify_parser.add_argument("--bundle", required=True, type=Path)
    for child in (create_parser, verify_parser):
        child.add_argument("--target", required=True)
        child.add_argument("--variant", required=True, choices=("default", "simdutf"))
    matrix_parser = sub.add_parser("matrix")
    matrix_parser.add_argument("bundles", nargs="+", type=Path)
    args = parser.parse_args(argv)
    pins = json.loads(generator.PINS_PATH.read_text())
    generator.verify_native_patches(pins)
    if args.command == "create":
        result = create(args.out, args.archive, args.binding, args.target, args.variant, pins)
    elif args.command == "verify":
        result = verify(args.bundle, args.target, args.variant, pins)
    else:
        check_matrix(args.bundles, pins)
        result = {"sdkMatrixBytesVerified": True, "releaseApproved": False,
                  "cargoPackageVerified": False, "published": False}
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
