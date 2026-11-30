#!/usr/bin/env python3
"""Manual-CI reuse of finite, reviewed native SDK artifacts. No source fallback."""
import argparse
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import zipfile

import generate_158 as generator
import reuse_candidate_sdk_158 as reuse
import sdk_bundle_158 as sdk_bundle


RUNTIME_STEPS = {
    "turbo-dom-v8 tests (fork regression tests + build.rs pin test)",
    "turbo-dom-v8 doctests",
    "turbo-dom-browser-env tests (default features)",
    "turbo-dom-browser-env tests (host-internals, test-support)",
    "turbo-dom-browser-env tests (split install path, turbo-dom#249)",
    "turbo-dom-browser-env tests (startup snapshot install path, turbo-dom#249)",
}


def github(path, output=None):
    command = ["gh", "api", "--allow-escape-sequences", "repos/miaskiewicz/turbo-dom/" + path]
    if output is None:
        return json.loads(subprocess.check_output(command, text=True))
    with output.open("wb") as stream:
        subprocess.run(command, stdout=stream, check=True)


def context():
    if (os.environ.get("GITHUB_ACTIONS") != "true"
            or os.environ.get("GITHUB_EVENT_NAME") != "workflow_dispatch"
            or os.environ.get("GITHUB_REPOSITORY") != "miaskiewicz/turbo-dom"):
        raise ValueError("reviewed native SDK reuse is restricted to explicit producer manual CI")
    if (not re.fullmatch(r"[0-9a-f]{40}", os.environ.get("GITHUB_SHA", ""))
            or not re.fullmatch(r"[1-9][0-9]*", os.environ.get("GITHUB_RUN_ID", ""))
            or not os.environ.get("GITHUB_JOB")):
        raise ValueError("current CI validation source/run/job identity is required")


def restore(output, gn_out, target, variant, pins):
    context()
    pin = sdk_bundle.sdk_pin(pins, target, variant)
    required = {"ci_repository_commit", "ci_run_id", "candidate_artifact_id", "candidate_zip_sha256"}
    if not required <= pin.keys():
        raise ValueError("reviewed CI artifact provenance is missing for this pair; no source fallback")
    if (not re.fullmatch(r"[0-9a-f]{40}", pin["ci_repository_commit"])
            or not re.fullmatch(r"[0-9a-f]{64}", pin["candidate_zip_sha256"])
            or any(type(pin[key]) is not int or pin[key] <= 0 for key in ("ci_run_id", "candidate_artifact_id"))):
        raise ValueError("invalid reviewed artifact provenance")
    if output.exists() or gn_out.exists():
        raise ValueError("reviewed restore outputs must not exist")
    artifact_id = pin["candidate_artifact_id"]
    metadata = github(f"actions/artifacts/{artifact_id}")
    source_run = metadata.get("workflow_run", {})
    if (metadata.get("id") != artifact_id or metadata.get("expired") is not False
            or metadata.get("name") != f"sdk-candidate-{target}-{variant}"
            or source_run.get("id") != pin["ci_run_id"]
            or source_run.get("head_sha") != pin["ci_repository_commit"]):
        raise ValueError("artifact identity, expiry or original source differs")
    expiry = datetime.fromisoformat(metadata["expires_at"].replace("Z", "+00:00"))
    if expiry.tzinfo is None or datetime.now(timezone.utc) >= expiry:
        raise ValueError("reviewed artifact expired; no source fallback")
    job_id = pin.get("validation_ci_job_id", pin.get("ci_job_id"))
    if type(job_id) is not int or job_id <= 0:
        raise ValueError("reviewed successful native validation job is missing")
    job = github(f"actions/jobs/{job_id}")
    validation_run = pin.get("validation_ci_run_id", pin["ci_run_id"])
    validation_source = pin.get("validation_repository_commit", pin["ci_repository_commit"])
    if (job.get("run_id") != validation_run or job.get("head_sha") != validation_source
            or job.get("status") != "completed" or job.get("conclusion") != "success"
            or not re.search(re.escape(target) + r",\s*" + re.escape(variant) + r"\)", job.get("name", ""))):
        raise ValueError("reviewed native runtime validation is not successful for this exact pair/source")
    successful = {step.get("name") for step in job.get("steps", [])
                  if step.get("status") == "completed" and step.get("conclusion") == "success"}
    if not RUNTIME_STEPS <= successful:
        raise ValueError("reviewed native runtime checks were skipped, missing or unsuccessful")
    output.mkdir(parents=True)
    archive_zip = output / "artifact.zip"
    github(f"actions/artifacts/{artifact_id}/zip", archive_zip)
    if sdk_bundle.digest(archive_zip) != pin["candidate_zip_sha256"]:
        raise ValueError("downloaded artifact ZIP differs from reviewed bytes")
    archive_name = "rusty_v8.lib" if target.endswith("windows-msvc") else "librusty_v8.a"
    required_files = {"candidate.json", "args.gn", "pins-158.json", archive_name, "src_binding.rs"}
    allowed_files = required_files | {"native-toolchain-158.json"}
    bundle = output / "candidate"
    bundle.mkdir()
    with zipfile.ZipFile(archive_zip) as zipped:
        members = zipped.infolist()
        names = {member.filename for member in members}
        if (len(names) != len(members) or not required_files <= names or not names <= allowed_files
                or sum(member.file_size for member in members) > 1024 * 1024 * 1024):
            raise ValueError("unsafe candidate ZIP inventory or size")
        for member in members:
            if member.is_dir() or stat.S_ISLNK(member.external_attr >> 16) or member.file_size == 0:
                raise ValueError("candidate ZIP members must be nonempty regular files")
            with zipped.open(member) as source, (bundle / member.filename).open("wb") as destination:
                shutil.copyfileobj(source, destination)
    candidate = json.loads((bundle / "candidate.json").read_text())
    config = {"schema": 1, "repository": "miaskiewicz/turbo-dom", "runId": pin["ci_run_id"],
              "expiresAt": metadata["expires_at"], "repositoryCommit": pin["ci_repository_commit"],
              "target": target, "variants": {variant: {
                  "artifactId": artifact_id, "archiveSha256": pin["archive_sha256"],
                  "bindingSha256": pin["src_binding_sha256"],
                  "candidateSha256": sdk_bundle.digest(bundle / "candidate.json"),
                  "filesSha256": candidate["filesSha256"]}}}
    # The outer ZIP digest is independently pinned. Its original manifest and
    # every member are then checked by the existing reviewed-reuse verifier.
    environment = reuse.restore(bundle, gn_out, target, variant, pins, config)
    native = bundle / "native-toolchain-158.json"
    if native.is_file():
        shutil.copyfile(native, gn_out.parent.parent / native.name)
    receipt_path = gn_out / "reviewed-candidate-restore.json"
    receipt = json.loads(receipt_path.read_text())
    receipt.update({"containerZipVerified": True, "artifactZipSha256": pin["candidate_zip_sha256"],
                    "validatedOriginalJob": job_id, "validationRunId": validation_run,
                    "validationSourceCommit": validation_source, "artifactExpiresAt": metadata["expires_at"],
                    "activeSdkPinVerified": True,
                    "currentValidationSourceCommit": os.environ["GITHUB_SHA"],
                    "currentValidationRunId": os.environ["GITHUB_RUN_ID"],
                    "currentValidationJob": os.environ["GITHUB_JOB"]})
    receipt_path.write_text(json.dumps(receipt, indent=2) + "\n")
    (output / "artifact-metadata.json").write_text(json.dumps(metadata, indent=2) + "\n")
    (output / "validation-job.json").write_text(json.dumps(job, indent=2) + "\n")
    return environment


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--gn-out", type=Path, required=True)
    parser.add_argument("--target", required=True)
    parser.add_argument("--variant", choices=("default", "simdutf"), required=True)
    args = parser.parse_args()
    context()
    pins = json.loads(generator.PINS_PATH.read_text())
    result = restore(args.out.resolve(), args.gn_out.resolve(), args.target, args.variant, pins)
    print("\n".join(key + "=" + value for key, value in result.items()))


if __name__ == "__main__":
    main()
