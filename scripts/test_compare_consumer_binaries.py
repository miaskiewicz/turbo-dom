"""The paired consumer runner must reject differing test results and evidence reuse."""

import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


SCRIPT = Path(__file__).resolve().parent / "agent/compare-consumer-binaries.py"


class ConsumerBinaryComparison(unittest.TestCase):
    def test_result_drift_is_not_reported_as_a_speedup(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            project = root / "project"
            (project / "src").mkdir(parents=True)
            (project / "src/a.test.ts").write_text("", encoding="utf-8")
            subprocess.run(["git", "init", "-q", str(project)], check=True)
            subprocess.run(["git", "-C", str(project), "add", "src/a.test.ts"], check=True)
            subprocess.run(
                ["git", "-C", str(project), "-c", "user.name=Test", "-c",
                 "user.email=test@example.invalid", "commit", "-qm", "test fixture"],
                check=True,
            )
            chai = root / "chai.js"
            chai.write_text("", encoding="utf-8")
            baseline = root / "baseline"
            candidate = root / "candidate"
            for binary, count in ((baseline, 1), (candidate, 2)):
                binary.write_text(
                    f"#!/bin/sh\nprintf ' Test Files  1 passed (1)\\n      Tests  {count} passed ({count})\\n'\n",
                    encoding="utf-8",
                )
                binary.chmod(0o755)
            out = root / "evidence"
            command = [
                sys.executable,
                str(SCRIPT),
                "--project",
                str(project),
                "--baseline",
                str(baseline),
                "--candidate",
                str(candidate),
                "--chai",
                str(chai),
                "--sample",
                "1",
                "--pairs",
                "1",
                "--out",
                str(out),
            ]
            result = subprocess.run(command, capture_output=True, text=True, check=False)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("result counts differ", result.stderr)
            receipt = json.loads((out / "receipt.json").read_text(encoding="utf-8"))
            self.assertEqual(len(receipt["runs"]), 2)
            self.assertNotIn("median_pair_gain_percent", receipt)
            rerun = subprocess.run(command, capture_output=True, text=True, check=False)
            self.assertNotEqual(rerun.returncode, 0)
            self.assertIn("refusing to overwrite existing evidence", rerun.stderr)


if __name__ == "__main__":
    unittest.main()
