"""Controls for the retired engine guard and local work archives."""
import json
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
GUARD = ROOT / "scripts/check-no-selector-dual.sh"


class SourceGuardTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.script = self.root / "scripts/check-no-selector-dual.sh"
        self.script.parent.mkdir()
        shutil.copyfile(GUARD, self.script)

    def run_guard(self):
        return subprocess.run(["sh", str(self.script), str(self.root)],
                              capture_output=True, text=True)

    def test_work_archives_are_not_production_sources(self):
        for directory in (".evidence", ".worktrees"):
            archive = self.root / directory / "saved"
            archive.mkdir(parents=True)
            (archive / "old.rs").write_text("selector" + "-dual")
            (archive / ("query_" + "frozen_old.rs")).write_text("")
        result = self.run_guard()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_coverage_receipt_can_name_guard_sources(self):
        receipt = self.root / "receipt.json"
        receipt.write_text(json.dumps({
            "scripts/" + GUARD.name: "a" * 64,
            "scripts/" + Path(__file__).name: "b" * 64,
        }))
        result = self.run_guard()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_real_sources_still_fail(self):
        source = self.root / "src"
        source.mkdir()
        (source / "old.rs").write_text("selector" + "-dual")
        self.assertEqual(self.run_guard().returncode, 1)

    def test_real_frozen_files_still_fail(self):
        (self.root / ("selector_" + "dual.rs")).write_text("")
        self.assertEqual(self.run_guard().returncode, 1)

    def test_historical_docs_are_allowed(self):
        (self.root / "history.md").write_text("selector" + "-dual")
        self.assertEqual(self.run_guard().returncode, 0)


if __name__ == "__main__":
    unittest.main()
