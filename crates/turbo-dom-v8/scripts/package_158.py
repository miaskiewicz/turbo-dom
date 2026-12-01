#!/usr/bin/env python3
"""Create a local-only, offline Chrome 158 crate candidate and identity receipt.

This does not publish, run native SDK runtime gates, or authorize a release. The
pinned upstream source archive must already exist locally. Cargo package runs
with --no-verify unless a reviewed SDK bundle is supplied for actual Cargo
packaged-consumer verification; native runtime gates remain separate.
"""
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import tarfile
import tempfile
import tomllib
from pathlib import Path, PurePosixPath

import generate_158 as generator
import sdk_bundle_158 as sdk_bundle


def cargo_names(names):
    """Cargo lists native Windows separators; .crate members always use POSIX names."""
    result = set()
    for raw in names:
        name = raw.replace("\\", "/")
        path = PurePosixPath(name)
        if (not name or path.is_absolute() or ".." in path.parts
                or ":" in name or path.as_posix() != name):
            raise ValueError("unsafe cargo package --list name")
        if name in result:
            raise ValueError("duplicate cargo package --list name")
        result.add(name)
    return result


def checked_payload(archive, expected_names, source, pins):
    """Reject missing, extra, unsafe or changed packaged source files."""
    prefix = f'{pins["package"]}-{pins["version"]}'
    payload = {}
    with tarfile.open(archive, "r:gz") as package:
        for member in package:
            if member.isdir():
                continue
            path = PurePosixPath(member.name)
            if (not member.isfile() or path.is_absolute() or ".." in path.parts
                    or len(path.parts) < 2 or path.parts[0] != prefix):
                raise ValueError("unsafe or unexpected archive member")
            name = PurePosixPath(*path.parts[1:]).as_posix()
            if name in payload:
                raise ValueError("duplicate archive member: " + name)
            payload[name] = package.extractfile(member).read()
    if set(payload) != cargo_names(expected_names):
        raise ValueError("archive file inventory differs from cargo package --list")
    required = {"Cargo.toml", "Cargo.toml.orig", "LICENSE", "build.rs",
                "src/binding.cc", "src/isolate.rs", "src/function.rs"}
    if not required <= payload.keys():
        raise ValueError("archive is missing required identity or source files")
    manifest = tomllib.loads(payload["Cargo.toml"].decode())
    package = manifest["package"]
    if (package["name"], package["version"], package.get("links")) != (
            pins["package"], pins["version"], "rusty_v8"):
        raise ValueError("packaged manifest identity differs from pins")
    for name, data in payload.items():
        if name == "Cargo.toml":
            continue  # Cargo normalizes this file; original is compared below.
        original = "Cargo.toml" if name == "Cargo.toml.orig" else name
        if original not in source or source[original] != data:
            raise ValueError("packaged source differs: " + name)
    return payload


def prepare(output, crate, source_archive, sdk=None, ci_candidate=None):
    if output == crate or crate in output.parents:
        raise ValueError("output must be outside the generated crate")
    pins = json.loads(generator.PINS_PATH.read_text())
    generator.verify_native_patches(pins)
    if sdk and ci_candidate:
        raise ValueError("choose reviewed bundle or same-job CI candidate, not both")
    candidate_proof = None
    if ci_candidate:
        import ci_candidate_sdk_158
        sdk_env, candidate_proof = ci_candidate_sdk_158.verify(*ci_candidate, pins)
    else:
        sdk_env = sdk_bundle.verify(*sdk, pins) if sdk else {}
    sdk_identity = sdk or ci_candidate
    archive = generator.source_archive(pins, source_archive)
    with tempfile.TemporaryDirectory(prefix="v8-158-verify-") as temporary:
        expected = generator.generate(archive, pins, Path(temporary))
    actual = generator.files(crate)
    actual.pop("Cargo.lock", None)
    if actual != expected:
        raise ValueError("generated crate differs from pinned source")
    output.mkdir(parents=True, exist_ok=False)
    source_dir = output / "source"
    shutil.copytree(crate, source_dir, ignore=shutil.ignore_patterns("Cargo.lock"))
    command = ["cargo", "package", "--manifest-path", str(source_dir / "Cargo.toml"),
               "--allow-dirty", "--offline", "--exclude-lockfile"]
    env = dict(os.environ, CARGO_TARGET_DIR=str(output / "target"))
    env.update(sdk_env)
    verification = ["--no-verify"]
    if sdk_identity:
        # Build-script bypasses must not turn a compile receipt into a docs/source-only run.
        for key in ("DOCS_RS", "DENO_TRYBUILD", "V8_FROM_SOURCE", "PRINT_GN_ARGS",
                    "RUSTY_V8_SKIP_DOWNLOAD"):
            env.pop(key, None)
        verification = ["--target", sdk_identity[1]]
        if sdk_identity[2] == "simdutf":
            verification += ["--features", "simdutf"]
    with (output / "package-list.log").open("w") as listing:
        subprocess.run([*command, "--list"], env=env, stdout=listing, check=True)
    names = (output / "package-list.log").read_text().splitlines()
    with (output / "package.log").open("w") as log:
        subprocess.run([*command, *verification], env=env, stdout=log,
                       stderr=subprocess.STDOUT, check=True)
    package = output / "target" / "package" / f'{pins["package"]}-{pins["version"]}.crate'
    payload = checked_payload(package, names, expected, pins)
    receipt = {"name": pins["package"], "version": pins["version"],
               "chromeVersion": pins["v8"]["chrome_version"],
               "v8Revision": pins["v8"]["chrome_revision"],
               "sourceCommit": pins["source"]["commit"],
               "sourceArchiveSha256": pins["source"]["sha256"],
               "generatedTreeSha256": pins["generated"]["tree_sha256"],
               "archiveSha256": hashlib.sha256(package.read_bytes()).hexdigest(),
               "archiveBytes": package.stat().st_size, "fileCount": len(payload),
               "cargoPackageVerified": sdk_identity is not None, "nativeSdkValidated": False,
               "verifiedTarget": sdk_identity[1] if sdk_identity else None,
               "verifiedVariant": sdk_identity[2] if sdk_identity else None,
               "published": False}
    if ci_candidate:
        after_environment, after_proof = ci_candidate_sdk_158.verify(*ci_candidate, pins)
        if after_environment != sdk_env or after_proof != candidate_proof:
            raise ValueError("SDK candidate changed during Cargo package verification")
        receipt.update({"cargoPackageCommand": [*command, *verification],
                        "sdkCandidateProof": candidate_proof,
                        "sdkCandidatePromotedToReviewedPin": False})
    (output / "receipt.json").write_text(json.dumps(receipt, indent=2) + "\n")
    return receipt


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", required=True, type=Path,
                        help="new directory for the local artifact and evidence")
    parser.add_argument("--crate", type=Path, default=generator.OUTPUT)
    parser.add_argument("--archive", type=Path,
                        help="local checksum-pinned upstream source archive")
    parser.add_argument("--sdk-bundle", type=Path)
    parser.add_argument("--target")
    parser.add_argument("--variant", choices=("default", "simdutf"))
    args = parser.parse_args(argv)
    if any((args.sdk_bundle, args.target, args.variant)) and not all((args.sdk_bundle, args.target, args.variant)):
        parser.error("--sdk-bundle, --target and --variant must be supplied together")
    sdk = (args.sdk_bundle, args.target, args.variant) if args.sdk_bundle else None
    receipt = prepare(args.out.resolve(), args.crate.resolve(), args.archive, sdk)
    print(json.dumps(receipt))


if __name__ == "__main__":
    main()
