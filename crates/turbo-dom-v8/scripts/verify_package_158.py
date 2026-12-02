#!/usr/bin/env python3
"""Reproduce a 158 crate payload and execute its extracted native contracts offline.

No registry, upload or publication. Only the supplied target is compiled; its
binary must execute on this host. A successful receipt is not matrix acceptance.
"""
import argparse
from contextlib import nullcontext
import hashlib
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

import generate_158 as generator
import package_158 as package
import release_158 as release
import sdk_bundle_158 as sdk_bundle
from audit_release_158 import portable_manifest_bytes, payload_digest

CONTRACTS = ("chrome_158_identity", "fork_marker", "task_callbacks", "timezone_override")
BYPASSES = ("DOCS_RS", "DENO_TRYBUILD", "V8_FROM_SOURCE", "PRINT_GN_ARGS", "RUSTY_V8_SKIP_DOWNLOAD")


def verify(candidate, source_archive, bundle, target, variant, output, ci_candidate=False):
    if output.exists():
        raise ValueError("verification output must not exist")
    pins = json.loads(generator.PINS_PATH.read_text())
    generator.verify_native_patches(pins)
    candidate_proof = None
    if ci_candidate:
        import ci_candidate_sdk_158
        sdk_env, candidate_proof = ci_candidate_sdk_158.verify(bundle, target, variant, pins)
    else:
        sdk_env = sdk_bundle.verify(bundle, target, variant, pins)
    archive = generator.source_archive(pins, source_archive)
    raw = candidate.read_bytes()
    payload = release.payload(raw, pins)
    portable_manifest_bytes(payload["Cargo.toml"])
    if ci_candidate:
        output.mkdir(parents=True)
    reference_context = nullcontext(output) if ci_candidate else tempfile.TemporaryDirectory(prefix="v8-158-extracted-")
    with reference_context as temporary:
        generated = Path(temporary) / "generated"
        generator.generate(archive, pins, generated)
        # Compare the normalized Cargo manifest too, rather than trusting its
        # package identity while allowing dependency/build/source substitutions.
        if ci_candidate:
            expected = package.prepare(Path(temporary) / "reference", generated, archive,
                                       ci_candidate=(bundle, target, variant))
        else:
            expected = package.prepare(Path(temporary) / "reference", generated, archive)
        if ci_candidate and expected.get("cargoPackageVerified") is not True:
            raise ValueError("CI reference Cargo package verification did not execute")
        expected_crate = Path(temporary) / "reference/target/package" / candidate_name(pins)
        release.require_same_distribution(expected_crate.read_bytes(), raw, pins)
    if not ci_candidate:
        output.mkdir(parents=True)
    extracted = output / "extracted"
    for name, data in payload.items():
        path = extracted / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    env = dict(os.environ, CARGO_TARGET_DIR=str(output / "target"), CARGO_BUILD_JOBS="1")
    env.update(sdk_env)
    for key in BYPASSES:
        env.pop(key, None)
    command = ["cargo", "test", "--manifest-path", str(extracted / "Cargo.toml"),
               "--offline", "--release", "--target", target, "-j", "1"]
    if variant == "simdutf":
        command.extend(["--features", "simdutf"])
    for contract in CONTRACTS:
        command.extend(["--test", contract])
    command.extend(["--", "--test-threads=1"])
    invocation = {"command": command, "verifiedSdkEnvironment": sdk_env,
                  "removedBuildBypasses": list(BYPASSES)}
    if candidate_proof is not None:
        invocation["sdkCandidateProof"] = candidate_proof
    (output / "invocation.json").write_text(json.dumps(invocation, indent=2) + "\n")
    log = output / "contracts.log"
    with log.open("w") as stream:
        try:
            subprocess.run(command, env=env, stdout=stream, stderr=subprocess.STDOUT, check=True)
        except subprocess.CalledProcessError:
            stream.flush()
            sys.stderr.write(log.read_text(errors="replace"))
            raise
    receipt = {"target": target, "variant": variant,
               "packageSha256": hashlib.sha256(raw).hexdigest(),
               "packagePayloadSha256": payload_digest(raw, pins),
               "referencePackageSha256": expected["archiveSha256"],
               "generatedTreeSha256": pins["generated"]["tree_sha256"],
               "archiveSha256": sdk_env["RUSTY_V8_ARCHIVE_SHA256"],
               "bindingSha256": sdk_env["RUSTY_V8_SRC_BINDING_SHA256"],
               "contracts": list(CONTRACTS), "extractedContractsExecuted": True,
               "logSha256": sdk_bundle.digest(log),
               "releaseReady": False, "published": False, "publicationRouteEnabled": False}
    if ci_candidate:
        after_environment, after_proof = ci_candidate_sdk_158.verify(bundle, target, variant, pins)
        if after_environment != sdk_env or after_proof != candidate_proof:
            raise ValueError("SDK candidate changed during extracted execution")
        receipt.update({"sdkProofKind": "same-job-unreviewed-candidate-execution",
                        "sdkCandidateProof": candidate_proof,
                        "referenceCargoPackageVerified": expected["cargoPackageVerified"],
                        "referencePackageReceiptSha256": sdk_bundle.digest(output / "reference/receipt.json"),
                        "referencePackageLogSha256": sdk_bundle.digest(output / "reference/package.log"),
                        "sdkCandidatePromotedToReviewedPin": False})
    (output / "receipt.json").write_text(json.dumps(receipt, indent=2) + "\n")
    return receipt


def candidate_name(pins):
    return f'{pins["package"]}-{pins["version"]}.crate'


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", type=Path, required=True)
    parser.add_argument("--archive", type=Path, required=True)
    sdk = parser.add_mutually_exclusive_group(required=True)
    sdk.add_argument("--sdk-bundle", type=Path)
    sdk.add_argument("--ci-sdk-candidate", type=Path,
                     help="same-job producer CI execution only; never promotes reviewed SDK pins")
    parser.add_argument("--target", required=True)
    parser.add_argument("--variant", choices=("default", "simdutf"), required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args(argv)
    print(json.dumps(verify(args.candidate.resolve(), args.archive.resolve(),
                            (args.sdk_bundle or args.ci_sdk_candidate).resolve(), args.target, args.variant,
                            args.out.resolve(), ci_candidate=args.ci_sdk_candidate is not None), indent=2))


if __name__ == "__main__":
    main()
