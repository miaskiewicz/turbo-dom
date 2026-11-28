#!/usr/bin/env python3
"""Paired offline turbo-test binary comparison on a fixed real-project file sample."""

import argparse
import hashlib
import json
import os
import platform
import re
import statistics
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path


TEST_SUFFIXES = (".test.ts", ".test.tsx", ".test.js", ".test.jsx", ".spec.ts", ".spec.tsx")
FILES = re.compile(r"^\s*Test Files\s+(.+)$", re.MULTILINE)
TESTS = re.compile(r"^\s*Tests\s+(.+)$", re.MULTILINE)


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def project_identity(project: Path) -> dict:
    def git(*args: str) -> dict:
        result = subprocess.run(["git", "-C", str(project), *args], capture_output=True, check=False)
        return {"returncode": result.returncode, "stdout": result.stdout.decode("utf-8", errors="replace"),
                "stderr": result.stderr.decode("utf-8", errors="replace")}
    head = git("rev-parse", "HEAD")
    status = git("status", "--porcelain=v1", "--untracked-files=all")
    diff = subprocess.run(["git", "-C", str(project), "diff", "--binary", "HEAD", "--"],
                          capture_output=True, check=False)
    if head["returncode"] or status["returncode"] or diff.returncode:
        raise RuntimeError("could not establish project Git identity")
    return {"head": head, "status_porcelain_v1": status,
            "tracked_diff_sha256": hashlib.sha256(diff.stdout).hexdigest()}


def input_identity(project: Path, files: list[str], baseline: Path, candidate: Path, chai: Path) -> dict:
    paths = {"baseline": baseline, "candidate": candidate, "chai": chai,
             **{f"sample:{name}": project / name for name in files}}
    result = {}
    for name, path in paths.items():
        try:
            result[name] = {"path": str(path), "sha256": sha256(path)}
        except OSError as error:
            result[name] = {"path": str(path), "error": str(error)}
    return result


def sample_files(project: Path, limit: int) -> list[str]:
    files = sorted(
        path.relative_to(project).as_posix()
        for path in (project / "src").rglob("*")
        if path.is_file() and path.name.endswith(TEST_SUFFIXES)
    )
    if not files:
        raise ValueError(f"no test files under {project / 'src'}")
    if len(files) <= limit:
        return files
    stride = max(1, len(files) // limit)
    return files[::stride][:limit]


def run_one(
    label: str,
    ordinal: str,
    binary: Path,
    project: Path,
    chai: Path,
    files: list[str],
    out: Path,
) -> dict:
    command = [str(binary), "--jobs", "1", "--reporter=dot", *files]
    environment = dict(os.environ)
    environment["TURBO_CHAI"] = str(chai)
    environment.pop("TURBO_ESBUILD", None)
    started = time.perf_counter_ns()
    completed = subprocess.run(command, cwd=project, env=environment, capture_output=True, check=False)
    wall_ns = time.perf_counter_ns() - started
    log = out / f"{ordinal}-{label}.log"
    log.write_bytes(completed.stdout + b"\n--- STDERR ---\n" + completed.stderr)
    output = (completed.stdout + b"\n" + completed.stderr).decode("utf-8", errors="replace")
    files_match = FILES.search(output)
    tests_match = TESTS.search(output)
    if completed.returncode or files_match is None or tests_match is None:
        raise RuntimeError(f"{ordinal} {label} failed or lacks summary; see {log}")
    return {
        "label": label,
        "ordinal": ordinal,
        "wall_ms": round(wall_ns / 1_000_000, 3),
        "test_files": files_match.group(1),
        "tests": tests_match.group(1),
        "log": str(log),
        "log_sha256": sha256(log),
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--project", required=True, type=Path)
    parser.add_argument("--baseline", required=True, type=Path)
    parser.add_argument("--candidate", required=True, type=Path)
    parser.add_argument("--chai", required=True, type=Path)
    parser.add_argument("--sample", type=int, default=120)
    parser.add_argument("--pairs", type=int, default=7)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    if args.sample < 1 or args.pairs < 1:
        parser.error("--sample and --pairs must be positive")
    project, baseline, candidate, chai = (
        args.project.resolve(),
        args.baseline.resolve(),
        args.candidate.resolve(),
        args.chai.resolve(),
    )
    for path in (baseline, candidate, chai):
        if not path.is_file():
            parser.error(f"missing file: {path}")
    out = args.out.resolve()
    if out.exists() and any(out.iterdir()):
        parser.error(f"refusing to overwrite existing evidence in {out}")
    out.mkdir(parents=True, exist_ok=True)
    files = sample_files(project, args.sample)
    receipt = {
        "utc_started": datetime.now(timezone.utc).isoformat(),
        "project": str(project),
        "sample_count": len(files),
        "sample_files": files,
        "pairs": args.pairs,
        "correctness_scope": "equal reported summary strings and successful exit only; not exact test-output parity",
        "collector_sha256": sha256(Path(__file__).resolve()),
        "environment": {"platform": platform.platform(), "machine": platform.machine(),
                        "python": sys.version, "cwd": os.getcwd(),
                        "effective_overrides": {"TURBO_CHAI": str(chai), "TURBO_ESBUILD": "unset"},
                        "selected_variables": {key: os.environ[key] for key in
                            ("TZ", "LANG", "LC_ALL", "CI", "NODE_ENV") if key in os.environ}},
        "project_before": project_identity(project),
        "inputs_before": input_identity(project, files, baseline, candidate, chai),
        "baseline": {"path": str(baseline), "sha256": sha256(baseline)},
        "candidate": {"path": str(candidate), "sha256": sha256(candidate)},
        "chai": str(chai),
        "runs": [],
    }
    if any("error" in item for item in receipt["inputs_before"].values()):
        parser.error("cannot hash one or more inputs")
    binaries = {"baseline": baseline, "candidate": candidate}
    expected = None
    try:
        for label in ("baseline", "candidate"):
            result = run_one(label, "warmup", binaries[label], project, chai, files, out)
            receipt["runs"].append(result)
            expected = expected or (result["test_files"], result["tests"])
            if (result["test_files"], result["tests"]) != expected:
                raise RuntimeError("warmup result counts differ")
        for pair in range(1, args.pairs + 1):
            order = ("baseline", "candidate") if pair % 2 else ("candidate", "baseline")
            for label in order:
                result = run_one(label, f"pair{pair}", binaries[label], project, chai, files, out)
                receipt["runs"].append(result)
                if (result["test_files"], result["tests"]) != expected:
                    raise RuntimeError(f"result drift at pair {pair}: {label}")
    finally:
        receipt["inputs_after"] = input_identity(project, files, baseline, candidate, chai)
        try:
            receipt["project_after"] = project_identity(project)
        except (OSError, RuntimeError) as error:
            receipt["project_after"] = {"error": str(error)}
        receipt["inputs_unchanged"] = receipt["inputs_before"] == receipt["inputs_after"]
        receipt["project_state_unchanged"] = receipt["project_before"] == receipt["project_after"]
        (out / "receipt.json").write_text(json.dumps(receipt, indent=2) + "\n")
    if not receipt["inputs_unchanged"] or not receipt["project_state_unchanged"]:
        raise RuntimeError("input or project state changed during comparison; timing is invalid")
    deltas = []
    for pair in range(1, args.pairs + 1):
        results = {run["label"]: run["wall_ms"] for run in receipt["runs"] if run["ordinal"] == f"pair{pair}"}
        gain = (results["baseline"] - results["candidate"]) / results["baseline"] * 100
        deltas.append(gain)
        print(f"pair {pair}: baseline={results['baseline']:.3f}ms candidate={results['candidate']:.3f}ms gain={gain:+.3f}%")
    median = statistics.median(deltas)
    wins = sum(delta > 0 for delta in deltas)
    receipt["median_pair_gain_percent"] = median
    receipt["candidate_wins"] = wins
    receipt["utc_finished"] = datetime.now(timezone.utc).isoformat()
    (out / "receipt.json").write_text(json.dumps(receipt, indent=2) + "\n")
    print(f"median pair gain={median:+.3f}% candidate wins={wins}/{args.pairs}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
