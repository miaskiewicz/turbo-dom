#!/usr/bin/env python3
"""ABBA process pairs using the production fast_read_bench example."""
import argparse
import hashlib
import json
from pathlib import Path
import statistics
import subprocess

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--binary", type=Path, required=True)
parser.add_argument("--out", type=Path, required=True)
parser.add_argument("--baseline-binary", type=Path, help="compare candidate-fast to old-fast instead of disabling Fast API")
parser.add_argument("--pairs", type=int, default=7)
parser.add_argument("--documents", type=int, nargs="+", default=[1, 8, 32])
parser.add_argument("--build-description", default="unspecified")
args = parser.parse_args()
if args.pairs < 1 or any(count < 1 for count in args.documents):
    parser.error("pairs and document counts must be positive")
binary = args.binary.resolve(strict=True)
baseline = args.baseline_binary.resolve(strict=True) if args.baseline_binary else None
kinds = ["candidate", "baseline"] if baseline else ["fast", "slow"]
binaries = {kinds[0]: binary, kinds[1]: baseline or binary}
initial_hashes = {kind: hashlib.sha256(path.read_bytes()).hexdigest() for kind, path in binaries.items()}
rows = []
summary = []
for documents in args.documents:
    gains = []
    all_times = {kind: [] for kind in kinds}
    for pair in range(args.pairs):
        times = {kind: [] for kind in kinds}
        for order, kind in enumerate([kinds[0], kinds[1], kinds[1], kinds[0]]):
            command = [str(binaries[kind]), "--documents", str(documents)]
            if not baseline and kind == "slow":
                command.append("--slow")
            completed = subprocess.run(command, capture_output=True, text=True, check=True)
            if completed.stderr.strip():
                raise RuntimeError(completed.stderr)
            result = json.loads(completed.stdout)
            assert result["documents"] == documents and result["slow"] == (not baseline and kind == "slow")
            assert result["nanoseconds"] > 0 and result["iterations"] == 100000
            assert result["optimizationStatus"] & 8 and result["loopStatusBefore"] & 8 and result["loopStatusAfter"] & 8
            rows.append({"kind": kind, "pair": pair, "order": order, **result})
            times[kind].append(result["nanoseconds"])
            all_times[kind].append(result["nanoseconds"] / result["iterations"])
        gains.append(100 * (1 - statistics.mean(times[kinds[0]]) / statistics.mean(times[kinds[1]])))
    summary.append({
        "documents": documents,
        "pairs": args.pairs,
        "gainsPercent": gains,
        "medianGainPercent": statistics.median(gains),
        "positivePairs": sum(gain > 0 for gain in gains),
        "medianNanosecondsPerCall": {kind: statistics.median(values) for kind, values in all_times.items()},
    })
for kind, path in binaries.items():
    assert hashlib.sha256(path.read_bytes()).hexdigest() == initial_hashes[kind], "binary changed during measurement"
report = {
    "schemaVersion": 1,
    "binary": str(binary),
    "binarySha256": initial_hashes[kinds[0]],
    "baselineBinary": str(baseline) if baseline else None,
    "baselineBinarySha256": initial_hashes[kinds[1]] if baseline else None,
    "build": args.build_description,
    "control": ("Candidate-fast vs baseline-fast; matched benchmark source/profile/SDK; Fast API enabled in both" if baseline else "Same production binary; V8 --turbo-fast-api-calls vs --no-turbo-fast-api-calls"),
    "timing": "100000 calls; startup, document creation, 10000 read warmups and 3x100000 loop warmups excluded; named loop optimized before and after timing",
    "scope": "Local steady-state microbenchmark; no end-to-end application claim",
    "summary": summary,
    "rows": rows,
}
args.out.write_text(json.dumps(report, indent=2) + "\n")
print(json.dumps(summary, indent=2))
