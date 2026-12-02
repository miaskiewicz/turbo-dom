#!/usr/bin/env python3
"""Resume only the immutable v0.8.8 release after its publication-tool failure."""
import argparse
import json
import os
import subprocess
from pathlib import Path

REPOSITORY = "miaskiewicz/turbo-dom"
SOURCE = "82d00da4e3a320aa9a18325f610c13a4fc233db2"
TAG_OBJECT = "f603216e292c3d1c7486d0092685cafc6c8af011"
RUN = 46889075533
REQUIRED_CI = {
    'ci / base / napi aarch64-apple-darwin',
    'ci / base / napi aarch64-unknown-linux-gnu',
    'ci / base / napi x86_64-pc-windows-msvc',
    'ci / base / napi x86_64-unknown-linux-gnu',
    'ci / base / napi x86_64-unknown-linux-musl',
    'ci / base / test (linux-x64)',
    'ci / base / wasm fallback',
    'ci / complexity / js (cc <= 9)',
    'ci / complexity / rust (cc <= 9)',
    'ci / coverage (turbo-dom >= 100%)',
    'ci / coverage (turbo-dom-browser-env >= 97.6%)',
    'ci / coverage (turbo-dom-computed-style-grammar >= 100%)',
    'ci / coverage (turbo-dom-layout >= 99.8%)',
    'ci / coverage (turbo-dom-layout-all-features >= 99.8%)',
    'ci / coverage (turbo-dom-parser >= 100%)',
    'ci / coverage (turbo-dom-raster >= 100%)',
    'ci / coverage (turbo-dom-raster-avif >= 100%)',
    'ci / coverage (turbo-dom-raster-jxl >= 100%)',
    'ci / guards',
    'ci / layout (macos-latest)',
    'ci / layout (ubuntu-latest)',
    'ci / msrv 1.89 (turbo-dom, -layout, -raster)',
    'ci / raster (macos-latest)',
    'ci / raster (ubuntu-latest)',
    'ci / v8 + browser-env (aarch64-apple-darwin, default)',
    'ci / v8 + browser-env (aarch64-apple-darwin, simdutf)',
    'ci / v8 + browser-env (aarch64-unknown-linux-gnu, default)',
    'ci / v8 + browser-env (aarch64-unknown-linux-gnu, simdutf)',
    'ci / v8 + browser-env (x86_64-pc-windows-msvc, default)',
    'ci / v8 + browser-env (x86_64-pc-windows-msvc, simdutf)',
    'ci / v8 + browser-env (x86_64-unknown-linux-gnu, default)',
    'ci / v8 + browser-env (x86_64-unknown-linux-gnu, simdutf)',
}
ALLOWED_SKIPS = {
    "ci / PARTIAL raster / ${{ matrix.label }} (strict + 100% coverage)",
    "ci / Reject conflicting partial validation modes",
}


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def verify(tag_ref, tag, run, jobs, artifacts):
    require(tag_ref["object"] == {"sha": TAG_OBJECT, "type": "tag", "url":
            f"https://api.github.com/repos/{REPOSITORY}/git/tags/{TAG_OBJECT}"}, "release tag changed")
    require(tag["tag"] == "v0.8.8" and tag["object"]["sha"] == SOURCE
            and tag["object"]["type"] == "commit", "release source changed")
    require(run["id"] == RUN and run["head_sha"] == SOURCE and run["head_branch"] == "v0.8.8"
            and run["event"] == "push" and run["status"] == "completed"
            and run["path"] == ".github/workflows/publish.yml", "unexpected original publication run")
    require(jobs["total_count"] == len(jobs["jobs"]), "incomplete job proof")
    names = [job["name"] for job in jobs["jobs"]]
    require(len(names) == len(set(names)), "duplicate job proof")
    by_name = {job["name"]: job for job in jobs["jobs"]}
    for name in REQUIRED_CI | {"preflight (versions + guards)",
                               "Attach napi .node prebuilts to the GitHub release"}:
        job = by_name.get(name, {})
        require(job.get("conclusion") == "success" and job.get("status") == "completed",
                f"required release gate not green: {name}")
    for job in jobs["jobs"]:
        if job["name"].startswith("ci / ") and job["name"] not in REQUIRED_CI:
            require(job["name"] in ALLOWED_SKIPS and job["conclusion"] == "skipped",
                    f"unexpected CI gate: {job['name']}")
    require(artifacts["total_count"] == len(artifacts["artifacts"]), "incomplete artifact proof")
    bindings = [item for item in artifacts["artifacts"] if item["name"].startswith("bindings-")]
    require(len(bindings) == 5 and all(not item["expired"] for item in bindings),
            "five live native binding artifacts required")
    return {"source_sha": SOURCE, "artifact_run": str(RUN), "source_tag": "v0.8.8"}


def api(path):
    return json.loads(subprocess.run(["gh", "api", f"repos/{REPOSITORY}/{path}"],
                                    check=True, capture_output=True, text=True).stdout)


def main():
    argparse.ArgumentParser(description=__doc__).parse_args()
    proof = verify(api("git/ref/tags/v0.8.8"), api(f"git/tags/{TAG_OBJECT}"),
                   api(f"actions/runs/{RUN}"), api(f"actions/runs/{RUN}/jobs?per_page=100"),
                   api(f"actions/runs/{RUN}/artifacts?per_page=100"))
    print(json.dumps(proof, indent=2))
    if os.environ.get("GITHUB_OUTPUT"):
        with Path(os.environ["GITHUB_OUTPUT"]).open("a") as output:
            for key, value in proof.items():
                output.write(f"{key}={value}\n")


if __name__ == "__main__":
    main()
