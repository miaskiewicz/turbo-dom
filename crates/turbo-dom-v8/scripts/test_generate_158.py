"""Checks for the Chrome 158 generator's workspace output contract."""
import importlib.util
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SCRIPT = Path(__file__).with_name("generate_158.py")
SPEC = importlib.util.spec_from_file_location("generate_158", SCRIPT)
GENERATOR = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(GENERATOR)


class OutputContractTests(unittest.TestCase):
    def test_default_output_is_cargo_patch_directory(self):
        self.assertEqual(GENERATOR.OUTPUT, GENERATOR.ROOT / "crate")

    def test_check_rejects_missing_and_drifted_output(self):
        with tempfile.TemporaryDirectory() as temp:
            output = Path(temp) / "crate"
            args = [str(SCRIPT), "--check", "--output", str(output)]
            with (mock.patch.object(sys, "argv", args),
                  mock.patch.object(GENERATOR, "verify_native_patches"),
                  mock.patch.object(GENERATOR, "source_archive"),
                  mock.patch.object(GENERATOR, "generate", return_value={"one": b"expected"})):
                with self.assertRaisesRegex(GENERATOR.GenerationError, "missing"):
                    GENERATOR.main()
                output.mkdir()
                (output / "one").write_bytes(b"wrong")
                with self.assertRaisesRegex(GENERATOR.GenerationError, "differs"):
                    GENERATOR.main()
                (output / "one").write_bytes(b"expected")
                GENERATOR.main()


if __name__ == "__main__":
    unittest.main()
