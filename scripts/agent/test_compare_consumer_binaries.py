"""Mock-only tests for the consumer comparison receipt and invalidation gates."""
import importlib.util
import io
import json
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

SCRIPT = Path(__file__).with_name("compare-consumer-binaries.py")
spec = importlib.util.spec_from_file_location("consumer_compare", SCRIPT)
compare = importlib.util.module_from_spec(spec)
spec.loader.exec_module(compare)


class ReceiptTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.project = self.root / "project"
        (self.project / "src").mkdir(parents=True)
        self.sample = self.project / "src" / "example.test.ts"
        self.sample.write_text("original")
        self.baseline = self.root / "baseline"
        self.candidate = self.root / "candidate"
        self.chai = self.root / "chai"
        for item in (self.baseline, self.candidate, self.chai):
            item.write_text(item.name)
        self.out = self.root / "receipt"
        self.args = ["compare", "--project", str(self.project), "--baseline", str(self.baseline),
                     "--candidate", str(self.candidate), "--chai", str(self.chai),
                     "--pairs", "1", "--out", str(self.out)]
        self.identity = {"head": "fixed", "status": "clean"}

    def run_main(self, identities, mutation=None):
        calls = []
        def run_one(label, ordinal, binary, project, chai, files, out):
            calls.append((ordinal, label))
            if mutation and len(calls) == 2:
                mutation()
            return {"label": label, "ordinal": ordinal, "wall_ms": 1.0,
                    "test_files": "1 passed", "tests": "1 passed"}
        with patch.object(sys, "argv", self.args), \
             patch.object(compare, "project_identity", side_effect=identities), \
             patch.object(compare, "run_one", side_effect=run_one):
            return compare.main()

    def test_success_preserves_order_and_qualifies_correctness(self):
        self.assertEqual(self.run_main([self.identity, self.identity]), 0)
        receipt = json.loads((self.out / "receipt.json").read_text())
        self.assertTrue(receipt["inputs_unchanged"])
        self.assertTrue(receipt["project_state_unchanged"])
        self.assertIn("not exact test-output parity", receipt["correctness_scope"])
        self.assertEqual([(r["ordinal"], r["label"]) for r in receipt["runs"]],
                         [("warmup", "baseline"), ("warmup", "candidate"),
                          ("pair1", "baseline"), ("pair1", "candidate")])

    def test_three_pairs_count_each_gain_and_win_once(self):
        self.args[self.args.index("--pairs") + 1] = "3"
        times = {
            ("pair1", "baseline"): 100.0, ("pair1", "candidate"): 90.0,
            ("pair2", "baseline"): 100.0, ("pair2", "candidate"): 110.0,
            ("pair3", "baseline"): 100.0, ("pair3", "candidate"): 80.0,
        }

        def run_one(label, ordinal, binary, project, chai, files, out):
            return {"label": label, "ordinal": ordinal,
                    "wall_ms": times.get((ordinal, label), 100.0),
                    "test_files": "1 passed", "tests": "1 passed"}

        output = io.StringIO()
        with patch.object(sys, "argv", self.args), \
             patch.object(compare, "project_identity", side_effect=[self.identity, self.identity]), \
             patch.object(compare, "run_one", side_effect=run_one), redirect_stdout(output):
            self.assertEqual(compare.main(), 0)
        receipt = json.loads((self.out / "receipt.json").read_text())
        self.assertEqual(receipt["pairs"], 3)
        self.assertEqual(len(receipt["runs"]), 8)
        self.assertEqual(receipt["candidate_wins"], 2)
        self.assertEqual(receipt["median_pair_gain_percent"], 10.0)
        self.assertIn("candidate wins=2/3", output.getvalue())
        self.assertEqual(
            [(row["ordinal"], row["label"]) for row in receipt["runs"][2:]],
            [("pair1", "baseline"), ("pair1", "candidate"),
             ("pair2", "candidate"), ("pair2", "baseline"),
             ("pair3", "baseline"), ("pair3", "candidate")],
        )

    def test_sample_or_binary_drift_invalidates_and_persists_receipt(self):
        for target in (self.sample, self.baseline, self.candidate, self.chai):
            with self.subTest(target=target):
                if self.out.exists():
                    for child in self.out.iterdir(): child.unlink()
                with self.assertRaisesRegex(RuntimeError, "timing is invalid"):
                    self.run_main([self.identity, self.identity], lambda: target.write_text("changed"))
                receipt = json.loads((self.out / "receipt.json").read_text())
                self.assertFalse(receipt["inputs_unchanged"])
                self.assertNotIn("median_pair_gain_percent", receipt)
                target.write_text("original" if target == self.sample else target.name)

    def test_git_error_after_run_invalidates_with_error_receipt(self):
        with self.assertRaisesRegex(RuntimeError, "timing is invalid"):
            self.run_main([self.identity, RuntimeError("git unavailable")])
        receipt = json.loads((self.out / "receipt.json").read_text())
        self.assertEqual(receipt["project_after"]["error"], "git unavailable")
        self.assertFalse(receipt["project_state_unchanged"])
        self.assertNotIn("median_pair_gain_percent", receipt)

    def test_git_error_before_run_fails_closed(self):
        with self.assertRaisesRegex(RuntimeError, "git unavailable"):
            self.run_main([RuntimeError("git unavailable")])
        self.assertFalse((self.out / "receipt.json").exists())

    def test_dirty_or_head_drift_invalidates(self):
        with self.assertRaisesRegex(RuntimeError, "timing is invalid"):
            self.run_main([self.identity, {"head": "changed", "status": "dirty"}])
        receipt = json.loads((self.out / "receipt.json").read_text())
        self.assertFalse(receipt["project_state_unchanged"])

    def test_project_identity_rejects_each_git_command_failure(self):
        for failed in range(3):
            with self.subTest(failed=failed):
                results = [SimpleNamespace(returncode=int(i == failed), stdout=b"", stderr=b"error")
                           for i in range(3)]
                with patch.object(compare.subprocess, "run", side_effect=results):
                    with self.assertRaisesRegex(RuntimeError, "Git identity"):
                        compare.project_identity(self.project)


if __name__ == "__main__":
    unittest.main()
