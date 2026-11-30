#!/usr/bin/env python3
"""Fail-closed, manual-CI-only reuse of finite reviewed SDK candidates. Never accepts a release."""
import argparse
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import shutil

from candidate_sdk_158 import digest
from sdk_bundle_158 import identity

CONFIG = Path(__file__).with_name("reviewed-sdk-candidates-158.json")
INVENTORY = {"candidate.json", "args.gn", "pins-158.json", "librusty_v8.a", "src_binding.rs"}


def verify(bundle, target, variant, pins, config, now=None):
    if config["schema"] != 1 or config["repository"] != "miaskiewicz/turbo-dom":
        raise ValueError("unrecognized reviewed candidate configuration")
    now = now or datetime.now(timezone.utc)
    if now >= datetime.fromisoformat(config["expiresAt"].replace("Z", "+00:00")):
        raise ValueError("reviewed candidate expired; no source-build fallback")
    if target != config["target"] or variant not in config["variants"]:
        raise ValueError("target/variant not reviewed for reuse")
    if bundle.is_symlink() or not bundle.is_dir():
        raise ValueError("candidate must be a real directory")
    archive_name = "rusty_v8.lib" if target.endswith("windows-msvc") else "librusty_v8.a"
    reviewed = config["variants"][variant]
    inventory = (INVENTORY - {"librusty_v8.a"}) | {archive_name}
    if "native-toolchain-158.json" in reviewed["filesSha256"]:
        inventory.add("native-toolchain-158.json")
    files = {path.name for path in bundle.iterdir()}
    if files != inventory:
        raise ValueError("candidate inventory differs")
    for path in bundle.iterdir():
        if path.is_symlink() or not path.is_file() or path.stat().st_size == 0:
            raise ValueError("candidate file is not a nonempty regular file")
    if digest(bundle / "candidate.json") != reviewed["candidateSha256"]:
        raise ValueError("candidate manifest differs from reviewed bytes")
    candidate = json.loads((bundle / "candidate.json").read_text())
    expected_keys = {"schema", "status", "runtimeAcceptanceEstablished", "published",
                     "repositoryCommit", "target", "variant", "sourceIdentity", "filesSha256"}
    if set(candidate) != expected_keys or candidate["schema"] != 1:
        raise ValueError("candidate schema differs")
    if (candidate["status"] != "candidate" or candidate["published"] is not False
            or candidate["runtimeAcceptanceEstablished"] is not False):
        raise ValueError("candidate qualification differs; acceptance is never inferred")
    if (candidate["repositoryCommit"] != config["repositoryCommit"]
            or candidate["target"] != target or candidate["variant"] != variant):
        raise ValueError("candidate provenance differs")
    source = json.loads((bundle / "pins-158.json").read_text())
    if source != candidate["sourceIdentity"] or identity(source) != identity(pins):
        raise ValueError("candidate source identity differs from current pins")
    hashes = candidate["filesSha256"]
    if set(hashes) != inventory - {"candidate.json"}:
        raise ValueError("candidate digest inventory differs")
    if hashes != reviewed["filesSha256"]:
        raise ValueError("candidate digests differ from reviewed inventory")
    if any(digest(bundle / name) != sha for name, sha in hashes.items()):
        raise ValueError("candidate file digest differs")
    if (hashes[archive_name] != reviewed["archiveSha256"]
            or hashes["src_binding.rs"] != reviewed["bindingSha256"]):
        raise ValueError("candidate SDK differs from reviewed bytes")
    return candidate


def restore(bundle, gn_out, target, variant, pins, config, now=None):
    candidate = verify(bundle, target, variant, pins, config, now)
    if gn_out.exists():
        raise ValueError("restore output already exists; refusing stale SDK environment")
    gn_out.mkdir(parents=True)
    (gn_out / "obj").mkdir()
    archive_name = "rusty_v8.lib" if target.endswith("windows-msvc") else "librusty_v8.a"
    for name in (archive_name, "src_binding.rs", "args.gn"):
        destination = gn_out / "obj" / name if name == archive_name else gn_out / name
        shutil.copyfile(bundle / name, destination)
        if digest(destination) != candidate["filesSha256"][name]:
            raise ValueError("restored candidate digest differs")
    receipt = {"schema": 1, "validationOnly": True,
               "containerZipVerified": False, "payloadFilesVerified": True,
               "sourceRunId": config["runId"],
               "artifactId": config["variants"][variant]["artifactId"],
               "sourceRepositoryCommit": candidate["repositoryCommit"],
               "target": target, "variant": variant, "candidate": candidate,
               "runtimeAcceptanceEstablished": False, "published": False}
    (gn_out / "reviewed-candidate-restore.json").write_text(json.dumps(receipt, indent=2) + "\n")
    return {"RUSTY_V8_ARCHIVE": str((gn_out / "obj" / archive_name).resolve()),
            "RUSTY_V8_ARCHIVE_SHA256": candidate["filesSha256"][archive_name],
            "RUSTY_V8_SRC_BINDING_PATH": str((gn_out / "src_binding.rs").resolve()),
            "RUSTY_V8_SRC_BINDING_SHA256": candidate["filesSha256"]["src_binding.rs"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bundle", required=True, type=Path)
    parser.add_argument("--gn-out", required=True, type=Path)
    parser.add_argument("--target", required=True)
    parser.add_argument("--variant", required=True)
    args = parser.parse_args()
    if os.environ.get("GITHUB_EVENT_NAME") != "workflow_dispatch":
        raise ValueError("candidate reuse is available only to explicit manual validation")
    if os.environ.get("GITHUB_REPOSITORY") != "miaskiewicz/turbo-dom":
        raise ValueError("candidate reuse repository differs")
    root = Path(__file__).resolve().parents[3]
    config = json.loads(CONFIG.read_text())
    pins = json.loads((root / "crates/turbo-dom-v8/pins-158.json").read_text())
    result = restore(args.bundle, args.gn_out, args.target, args.variant, pins, config)
    # Nothing reaches GITHUB_ENV until every byte and the restore receipt are verified.
    print("\n".join(key + "=" + value for key, value in result.items()))


if __name__ == "__main__":
    main()
