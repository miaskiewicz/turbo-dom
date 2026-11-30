"""Verify same-job SDK candidate bytes for CI execution, never reviewed release pins."""
import json
import os
import re

import sdk_bundle_158 as sdk_bundle

FIELDS = {"schema", "status", "runtimeAcceptanceEstablished", "published", "repositoryCommit",
          "target", "variant", "sourceIdentity", "filesSha256"}


def verify(bundle, target, variant, pins):
    if (os.environ.get("GITHUB_ACTIONS") != "true"
            or os.environ.get("GITHUB_REPOSITORY") != "miaskiewicz/turbo-dom"):
        raise ValueError("fresh candidate execution is restricted to producer CI")
    commit = os.environ.get("GITHUB_SHA", "")
    if not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise ValueError("CI must identify its exact source commit")
    run_id = os.environ.get("GITHUB_RUN_ID", "")
    job = os.environ.get("GITHUB_JOB", "")
    if not re.fullmatch(r"[1-9][0-9]*", run_id) or not job:
        raise ValueError("CI must identify its run and job")
    if (target, variant) not in sdk_bundle.MATRIX:
        raise ValueError("unsupported target/variant")
    if bundle.is_symlink() or not bundle.is_dir():
        raise ValueError("candidate must be a regular directory")
    archive = "rusty_v8.lib" if target.endswith("windows-msvc") else "librusty_v8.a"
    required = {archive, "src_binding.rs", "args.gn", "pins-158.json"}
    files = {path.name for path in bundle.iterdir()}
    allowed = required | {"candidate.json", "native-toolchain-158.json"}
    if not (required | {"candidate.json"}).issubset(files) or not files.issubset(allowed):
        raise ValueError("unexpected candidate inventory")
    for path in bundle.iterdir():
        if path.is_symlink() or not path.is_file() or path.stat().st_size == 0:
            raise ValueError("candidate files must be nonempty and regular")
    candidate = json.loads((bundle / "candidate.json").read_text())
    if (set(candidate) != FIELDS or type(candidate["schema"]) is not int or candidate["schema"] != 1
            or candidate["status"] != "candidate" or candidate["published"] is not False
            or candidate["runtimeAcceptanceEstablished"] is not False):
        raise ValueError("candidate schema/qualification differs")
    if (candidate["repositoryCommit"], candidate["target"], candidate["variant"]) != (commit, target, variant):
        raise ValueError("candidate must have been built for this exact CI commit and pair")
    source = json.loads((bundle / "pins-158.json").read_text())
    if source != candidate["sourceIdentity"] or sdk_bundle.identity(source) != sdk_bundle.identity(pins):
        raise ValueError("candidate source identity differs from current pins")
    hashes = candidate["filesSha256"]
    if not isinstance(hashes, dict) or set(hashes) != files - {"candidate.json"}:
        raise ValueError("candidate hash inventory differs")
    for name, value in hashes.items():
        if not isinstance(value, str) or not re.fullmatch(r"[0-9a-f]{64}", value) or sdk_bundle.digest(bundle / name) != value:
            raise ValueError("candidate file digest differs: " + name)
    environment = {"RUSTY_V8_ARCHIVE": str((bundle / archive).resolve()),
            "RUSTY_V8_ARCHIVE_SHA256": hashes[archive],
            "RUSTY_V8_SRC_BINDING_PATH": str((bundle / "src_binding.rs").resolve()),
            "RUSTY_V8_SRC_BINDING_SHA256": hashes["src_binding.rs"]}
    proof = {"repository": os.environ["GITHUB_REPOSITORY"], "sourceCommit": commit,
             "runId": run_id, "job": job, "target": target, "variant": variant,
             "manifestSha256": sdk_bundle.digest(bundle / "candidate.json"),
             "filesSha256": hashes.copy(), "sourceIdentity": sdk_bundle.identity(source),
             "runtimeAcceptanceEstablished": False, "published": False}
    return environment, proof
