#!/usr/bin/env python3
"""Offline audit of reviewed 158 evidence, never publication authorization.

Receipts and logs are trusted review inputs, not cryptographic attestations of
execution. This validates their identities, completeness and local bytes only.
"""
import argparse
import hashlib
import json
import re
import tarfile
import tomllib
from pathlib import Path

import generate_158 as generator
import release_158 as release
import sdk_bundle_158 as sdk_bundle

SCHEMA = 1
CHECKS = {"runtime", "link", "callback", "timezone", "extractedConsumerBuild", "extractedConsumerExec"}
PROVENANCE = {"repository", "workflow", "runId", "job", "sourceCommit", "evidence"}
EVIDENCE_ERRORS = (ValueError, OSError, KeyError, TypeError, tarfile.TarError)
HEX40 = re.compile(r"[0-9a-f]{40}\Z")


def exact(record, keys, description):
    if not isinstance(record, dict) or set(record) != set(keys):
        raise ValueError(description + " fields differ from schema")


def local_file(root, name):
    if not isinstance(name, str) or not name or Path(name).is_absolute():
        raise ValueError("evidence paths must be nonempty relative paths")
    path = root / name
    if ".." in Path(name).parts or any(part.is_symlink() for part in [path, *path.parents]):
        raise ValueError("unsafe evidence path")
    if not path.is_file() or path.stat().st_size == 0:
        raise ValueError("evidence must be a nonempty regular file: " + name)
    return path


def checked_file(root, record):
    exact(record, {"path", "sha256"}, "file")
    path = local_file(root, record["path"])
    if sdk_bundle.digest(path) != record["sha256"]:
        raise ValueError("evidence digest differs: " + record["path"])
    return path


def portable_manifest_bytes(raw):
    manifest = tomllib.loads(raw.decode("utf-8"))
    if "patch" in manifest or "replace" in manifest or "workspace" in manifest:
        raise ValueError("consumer manifest must be standalone without dependency overrides")
    def dependencies(value):
        if isinstance(value, dict):
            for key, child in value.items():
                if key in {"dependencies", "dev-dependencies", "build-dependencies"}:
                    if not isinstance(child, dict):
                        raise ValueError("invalid dependency table")
                    for entry in child.values():
                        if isinstance(entry, dict) and {"path", "git", "workspace"} & entry.keys():
                            raise ValueError("consumer manifest contains a local or git dependency")
                else:
                    dependencies(child)
    dependencies(manifest)


def payload_digest(raw, pins):
    files = release.payload(raw, pins)
    # Framing avoids ambiguity between names and contents; gzip metadata is irrelevant.
    digest = hashlib.sha256()
    for name, data in sorted(files.items()):
        for part in (name.encode("utf-8"), data):
            digest.update(len(part).to_bytes(8, "big"))
            digest.update(part)
    return digest.hexdigest()


def verify_pair(root, record, pins):
    exact(record, {"target", "variant", "sdkBundle", "provenance", "checks", "package",
                   "packagePayloadSha256", "packageReceipt", "runtimeVersion"}, "pair")
    pair = record["target"], record["variant"]
    if pair not in sdk_bundle.MATRIX:
        raise ValueError("unsupported target/variant")
    # Resolve only a local bundle; sdk_bundle verifies exact inventory and byte pins.
    bundle_manifest = local_file(root, record["sdkBundle"] + "/sdk.json")
    sdk_bundle.verify(bundle_manifest.parent, *pair, pins)
    pin = sdk_bundle.sdk_pin(pins, *pair)
    provenance = record["provenance"]
    exact(provenance, PROVENANCE, "provenance")
    if any(not isinstance(provenance[key], str) or not provenance[key] for key in PROVENANCE - {"evidence"}):
        raise ValueError("original provenance fields must be nonempty strings")
    if not HEX40.fullmatch(provenance["sourceCommit"]) or not re.fullmatch(r"[0-9]+", provenance["runId"]):
        raise ValueError("invalid original CI source/run identity")
    if provenance["repository"] != "miaskiewicz/turbo-dom":
        raise ValueError("unreviewed CI repository")
    checked_file(root, provenance["evidence"])
    exact(record["checks"], CHECKS, "checks")
    for check in record["checks"].values():
        exact(check, {"passed", "log", "archiveSha256", "bindingSha256"}, "check")
        if check["passed"] is not True:
            raise ValueError("runtime and extracted consumer checks must all pass")
        if (check["archiveSha256"], check["bindingSha256"]) != (pin["archive_sha256"], pin["src_binding_sha256"]):
            raise ValueError("check used another SDK archive or binding")
        checked_file(root, check["log"])
    if record["runtimeVersion"] != pins["v8"]["version"] + "-rusty":
        raise ValueError("runtime identity differs")
    archive = checked_file(root, record["package"])
    prepared = json.loads(checked_file(root, record["packageReceipt"]).read_text(encoding="utf-8"))
    if not isinstance(prepared, dict):
        raise ValueError("package preparation receipt must be an object")
    expected = {"name": pins["package"], "version": pins["version"],
                "sourceCommit": pins["source"]["commit"],
                "sourceArchiveSha256": pins["source"]["sha256"],
                "generatedTreeSha256": pins["generated"]["tree_sha256"],
                "archiveSha256": record["package"]["sha256"],
                "verifiedTarget": pair[0], "verifiedVariant": pair[1]}
    if any(prepared.get(key) != value for key, value in expected.items()):
        raise ValueError("package preparation identity differs")
    if prepared.get("cargoPackageVerified") is not True or prepared.get("published") is not False:
        raise ValueError("actual extracted Cargo verification receipt required")
    packaged = release.payload(archive.read_bytes(), pins)
    # Check the actual final crate, not a smoke harness's legitimate extracted-path dependency.
    portable_manifest_bytes(packaged["Cargo.toml"])
    fingerprint = payload_digest(archive.read_bytes(), pins)
    if fingerprint != record["packagePayloadSha256"]:
        raise ValueError("package payload identity differs")
    return pair, fingerprint


def audit(evidence, pins):
    generator.verify_native_patches(pins)
    root = evidence.parent.resolve()
    record = json.loads(evidence.read_text(encoding="utf-8"))
    exact(record, {"schema", "releaseCommit", "pinsSha256", "sourceArchive", "delivery", "pairs"}, "audit")
    if type(record["schema"]) is not int or record["schema"] != SCHEMA:
        raise ValueError("unsupported audit schema")
    if not isinstance(record["releaseCommit"], str) or not HEX40.fullmatch(record["releaseCommit"]):
        raise ValueError("release must identify a frozen full commit")
    if record["pinsSha256"] != sdk_bundle.digest(generator.PINS_PATH):
        raise ValueError("pins identity differs")
    if record["sourceArchive"]["sha256"] != pins["source"]["sha256"]:
        raise ValueError("upstream source archive differs from pins")
    checked_file(root, record["sourceArchive"])
    # Offline review does not establish a permanent public distribution. A finite
    # CI artifact is never silently relabeled as that distribution or acceptance.
    exact(record["delivery"], {"kind", "permanentDistributionEstablished"}, "delivery")
    if (record["delivery"]["kind"] != "reviewed-local-transfer"
            or record["delivery"]["permanentDistributionEstablished"] is not False):
        raise ValueError("only local transfer is supported; permanent delivery remains unreviewed")
    if not isinstance(record["pairs"], list):
        raise ValueError("pairs must be a list")
    seen, fingerprints = set(), set()
    for item in record["pairs"]:
        pair, fingerprint = verify_pair(root, item, pins)
        if pair in seen:
            raise ValueError("duplicate target/variant")
        seen.add(pair)
        fingerprints.add(fingerprint)
    if seen != sdk_bundle.MATRIX:
        raise ValueError("exact eight target/variant evidence records required")
    if len(fingerprints) != 1:
        raise ValueError("target packages contain different distribution bytes")
    return {"schema": SCHEMA, "reviewedEvidenceComplete": True,
            "releaseCommit": record["releaseCommit"], "verifiedPairs": len(seen),
            "packagePayloadSha256": fingerprints.pop(),
            "trustBoundary": "reviewed receipts and logs; no external execution attestation",
            "blockers": ["PERMANENT_DISTRIBUTION_UNREVIEWED", "PUBLICATION_NOT_AUTHORIZED"],
            "releaseReady": False, "published": False, "publicationRouteEnabled": False}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--evidence", type=Path, required=True)
    args = parser.parse_args(argv)
    pins = json.loads(generator.PINS_PATH.read_text(encoding="utf-8"))
    try:
        receipt = audit(args.evidence.resolve(), pins)
    except EVIDENCE_ERRORS as error:
        receipt = {"reviewedEvidenceComplete": False, "detail": str(error),
                   "releaseReady": False, "published": False, "publicationRouteEnabled": False}
        print(json.dumps(receipt, indent=2))
        return 1
    print(json.dumps(receipt, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
