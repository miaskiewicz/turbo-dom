#!/usr/bin/env python3
"""Fail-closed Chrome 158 release preparation; never uploads or publishes.

Requires all reviewed SDK bundles before packaging any target. Registry checks
are read-only and compare extracted payload bytes, never tar/gzip metadata.
The historical 150 release.py is intentionally independent.
"""
import argparse
import io
import json
import tarfile
import tomllib
import urllib.error
import urllib.request
from pathlib import Path, PurePosixPath

import generate_158 as generator
import package_158 as package
import sdk_bundle_158 as sdk_bundle

GENERATED_RECORDS = {"Cargo.lock", ".cargo_vcs_info.json"}


class ReleaseBlocked(ValueError):
    """An actionable release prerequisite failure, emitted as structured JSON."""
    def __init__(self, code, detail, **context):
        super().__init__(detail)
        self.receipt = {"releaseReady": False, "published": False,
                        "publicationRouteEnabled": False,
                        "code": code, "detail": detail, **context}


def preflight(root, pins):
    generator.verify_native_patches(pins)
    failures = []
    bundles = {}
    for target, variant in sorted(sdk_bundle.MATRIX):
        bundle = root / target / variant
        try:
            sdk_bundle.verify(bundle, target, variant, pins)
        except (ValueError, OSError, KeyError, TypeError) as error:
            failures.append({"target": target, "variant": variant,
                             "bundle": str(bundle), "reason": str(error)})
        else:
            bundles[target, variant] = bundle
    if failures:
        raise ReleaseBlocked("SDK_MATRIX_INCOMPLETE",
                             "Supply reviewed nonempty SDK archives and bindings for every target/variant; "
                             "add reviewed pins before bundling. No download fallback is permitted.",
                             failures=failures)
    return bundles


def payload(raw, pins):
    """Retain all distribution bytes except Cargo-generated records."""
    files = {}
    prefix = f'{pins["package"]}-{pins["version"]}'
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as archive:
        for member in archive:
            if member.isdir():
                continue
            path = PurePosixPath(member.name)
            if (not member.isfile() or path.is_absolute() or ".." in path.parts
                    or len(path.parts) < 2 or path.parts[0] != prefix):
                raise ReleaseBlocked("REGISTRY_PAYLOAD_INVALID", "Unsafe or unexpected package member")
            name = PurePosixPath(*path.parts[1:]).as_posix()
            if name in files:
                raise ReleaseBlocked("REGISTRY_PAYLOAD_INVALID", "Duplicate package member: " + name)
            files[name] = archive.extractfile(member).read()
    manifest = tomllib.loads(files.get("Cargo.toml", b"").decode())
    identity = manifest.get("package", {})
    if (identity.get("name"), identity.get("version"), identity.get("links")) != (
            pins["package"], pins["version"], "rusty_v8"):
        raise ReleaseBlocked("REGISTRY_IDENTITY_MISMATCH", "Published manifest differs from 158 pins")
    for required in ("LICENSE", "build.rs", "Cargo.toml.orig", "src/binding.cc",
                     "src/isolate.rs", "src/function.rs"):
        if required not in files:
            raise ReleaseBlocked("REGISTRY_PAYLOAD_INVALID", "Missing reviewed source: " + required)
    return {name: data for name, data in files.items() if name not in GENERATED_RECORDS}


def require_same_distribution(expected, actual, pins):
    left, right = payload(expected, pins), payload(actual, pins)
    differences = sorted(name for name in left.keys() | right.keys()
                         if left.get(name) != right.get(name))
    if differences:
        raise ReleaseBlocked("REGISTRY_SOURCE_MISMATCH", "Published crate bytes differ; never overwrite or skip",
                             differences=differences)


def published_archive(pins):
    name, version = pins["package"], pins["version"]
    def request(url):
        return urllib.request.Request(url, headers={"User-Agent": "turbo-dom-v8-158-release-prep"})
    try:
        with urllib.request.urlopen(request(f"https://crates.io/api/v1/crates/{name}/{version}"), timeout=30) as response:
            metadata = json.load(response)["version"]
    except urllib.error.HTTPError as error:
        error.close()
        if error.code == 404:
            return None
        raise
    if metadata.get("crate") != name or metadata.get("num") != version:
        raise ReleaseBlocked("REGISTRY_IDENTITY_MISMATCH", "Registry returned another package/version")
    with urllib.request.urlopen(request(f"https://static.crates.io/crates/{name}/{name}-{version}.crate"), timeout=30) as response:
        return response.read()


def prepare(output, crate, archive, sdk_root, target, variant, pins):
    bundles = preflight(sdk_root, pins)
    if (target, variant) not in bundles:
        raise ReleaseBlocked("UNSUPPORTED_TARGET", "Target/variant is outside the maintained release matrix")
    # package.prepare regenerates and compares exact source/patch/tree identity,
    # checks archive inventory, and invokes actual extracted-package Cargo verification.
    receipt = package.prepare(output, crate, archive, (bundles[target, variant], target, variant))
    if not receipt["cargoPackageVerified"]:
        raise ReleaseBlocked("PACKAGE_NOT_VERIFIED", "Actual Cargo packaged-consumer verification is required")
    receipt.update({"sdkMatrixBytesVerified": True, "releaseReady": False,
                    "publicationRouteEnabled": False})
    (output / "receipt.json").write_text(json.dumps(receipt, indent=2) + "\n")
    return receipt


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    check = sub.add_parser("preflight")
    check.add_argument("--sdk-root", required=True, type=Path)
    build = sub.add_parser("prepare")
    build.add_argument("--sdk-root", required=True, type=Path)
    build.add_argument("--out", required=True, type=Path)
    build.add_argument("--crate", default=generator.OUTPUT, type=Path)
    build.add_argument("--archive", required=True, type=Path)
    build.add_argument("--target", required=True)
    build.add_argument("--variant", required=True, choices=("default", "simdutf"))
    audit_parser = sub.add_parser("audit-plan", help="offline reviewed-evidence audit; never authorizes publication")
    audit_parser.add_argument("--evidence", required=True, type=Path)
    compare = sub.add_parser("registry-check")
    compare.add_argument("--candidate", required=True, type=Path)
    args = parser.parse_args(argv)
    pins = json.loads(generator.PINS_PATH.read_text())
    try:
        if args.command == "preflight":
            preflight(args.sdk_root, pins)
            result = {"sdkMatrixBytesVerified": True, "releaseReady": False, "published": False}
        elif args.command == "prepare":
            result = prepare(args.out.resolve(), args.crate.resolve(), args.archive,
                             args.sdk_root, args.target, args.variant, pins)
        elif args.command == "audit-plan":
            import audit_release_158
            try:
                result = audit_release_158.audit(args.evidence.resolve(), pins)
            except audit_release_158.EVIDENCE_ERRORS as error:
                raise ReleaseBlocked("EVIDENCE_INCOMPLETE", str(error)) from error
        else:
            expected = args.candidate.read_bytes()
            payload(expected, pins)
            actual = published_archive(pins)
            if actual is not None:
                require_same_distribution(expected, actual, pins)
            result = {"existingPublishedSourceVerified": actual is not None,
                      "registryVersionAbsent": actual is None, "published": False,
                      "releaseReady": False}
    except ReleaseBlocked as error:
        print(json.dumps(error.receipt, indent=2))
        return 1
    print(json.dumps(result, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
