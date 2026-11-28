import importlib.util
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("producer_gate", Path(__file__).with_name("chrome158_producer_gate.py"))
gate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)


class ProducerGateTests(unittest.TestCase):
    def test_actual_controls_and_missing_control(self):
        gate.validate_fixtures()
        with tempfile.TemporaryDirectory() as directory:
            with self.assertRaises(FileNotFoundError):
                gate.validate_fixtures(Path(directory))

    def test_sdk_requires_both_paths_and_recorded_hashes(self):
        with self.assertRaises(ValueError):
            gate.validate_sdk({})
        with patch.object(gate, "SDK", {"ARCHIVE": ("HASH", "wrong")}):
            with tempfile.NamedTemporaryFile() as artifact:
                with self.assertRaises(ValueError):
                    gate.validate_sdk({"ARCHIVE": artifact.name, "HASH": "wrong"})

    def test_source_build_override_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "V8_FROM_SOURCE"):
            gate.validate_sdk({"V8_FROM_SOURCE": "1"})

    def test_changed_probe_is_rejected(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "probe.js"
            path.write_text("altered")
            with patch.object(gate, "FIXTURES", {"probe.js": "0" * 64}):
                with self.assertRaisesRegex(ValueError, "control hash mismatch"):
                    gate.validate_fixtures(Path(directory))

    def test_zero_ignored_failed_and_short_runs_cannot_pass(self):
        ok = "test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out"
        self.assertTrue(gate.check_result(ok, 0, 16))
        self.assertFalse(gate.check_result(ok, 1, 16))
        self.assertFalse(gate.check_result(ok.replace("16 passed", "0 passed"), 0, 16))
        self.assertFalse(gate.check_result(ok.replace("0 ignored", "1 ignored"), 0, 16))
        self.assertFalse(gate.check_result(ok.replace("0 failed", "1 failed"), 0, 16))
        self.assertFalse(gate.check_result("", 0, 1))


if __name__ == "__main__":
    unittest.main()
