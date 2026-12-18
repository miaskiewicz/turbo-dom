"""Filesystem regression for node-gyp's cache versus --nodedir layouts."""
import hashlib
import importlib.util
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).with_name("prepare-promise-host-windows.py")
spec = importlib.util.spec_from_file_location("prepare_windows", SCRIPT)
prepare = importlib.util.module_from_spec(spec)
spec.loader.exec_module(prepare)


class WindowsImportLibraryTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="node headers ")
        self.addCleanup(self.temp.cleanup)
        self.prefix = Path(self.temp.name) / "26.11.0"
        self.source = self.prefix / "x64" / "node.lib"
        self.destination = self.prefix / "Release" / "node.lib"
        self.source.parent.mkdir(parents=True)

    def test_installed_cache_stages_exact_bytes_and_replaces_stale_library(self):
        data = b"!<arch>\nverified import library\x00\xff"
        self.source.write_bytes(data)
        self.assertFalse(self.destination.exists())
        receipt = prepare.stage_import_library(self.prefix)
        self.assertEqual(self.destination.read_bytes(), data)
        self.assertEqual(self.source.read_bytes(), data)
        self.assertEqual(receipt, {
            "source": str(self.source), "destination": str(self.destination),
            "sha256": hashlib.sha256(data).hexdigest(), "bytes": len(data)})
        self.destination.write_bytes(b"stale other version")
        prepare.stage_import_library(self.prefix)
        self.assertEqual(self.destination.read_bytes(), data)

    def test_missing_source_fails_without_trusting_existing_destination(self):
        self.destination.parent.mkdir()
        self.destination.write_bytes(b"stale")
        with self.assertRaises(FileNotFoundError):
            prepare.stage_import_library(self.prefix)
        self.assertEqual(self.destination.read_bytes(), b"stale")

    def test_empty_source_fails_before_creating_release_directory(self):
        self.source.write_bytes(b"")
        with self.assertRaisesRegex(ValueError, "Empty verified Node import library"):
            prepare.stage_import_library(self.prefix)
        self.assertFalse(self.destination.parent.exists())

    def test_destination_write_error_is_not_swallowed(self):
        self.source.write_bytes(b"verified")
        self.destination.parent.write_bytes(b"not a directory")
        with self.assertRaises(FileExistsError):
            prepare.stage_import_library(self.prefix)

    def test_cli_with_spaces_and_missing_argument(self):
        self.source.write_bytes(b"verified")
        result = subprocess.run([sys.executable, str(SCRIPT), str(self.prefix)],
                                capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(hashlib.sha256(b"verified").hexdigest(), result.stdout)
        self.assertEqual(self.destination.read_bytes(), b"verified")
        missing = subprocess.run([sys.executable, str(SCRIPT)], capture_output=True)
        self.assertEqual(missing.returncode, 2)


if __name__ == "__main__":
    unittest.main()
