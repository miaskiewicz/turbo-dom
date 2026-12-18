import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest import mock
from urllib.error import HTTPError

SPEC = importlib.util.spec_from_file_location("tarpaulin_installer", Path(__file__).with_name("install-tarpaulin-ci.py"))
INSTALLER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(INSTALLER)


class InstallerIntegrityTests(unittest.TestCase):
    def test_external_tool_flags_do_not_change_strict_product_environment(self):
        flags = {"RUSTFLAGS": "-D warnings", "CARGO_ENCODED_RUSTFLAGS": "product-flags",
                 "RUSTDOCFLAGS": "-D warnings", "CARGO_ENCODED_RUSTDOCFLAGS": "doc-flags", "PYTHONOPTIMIZE": "2"}
        with mock.patch.dict(os.environ, flags):
            child = INSTALLER.tool_environment(2, Path("isolated-target"))
            for key, value in flags.items():
                self.assertNotIn(key, child)
                self.assertEqual(os.environ[key], value)
            self.assertEqual(child["CARGO_BUILD_JOBS"], "2")
            self.assertEqual(child["CARGO_TARGET_DIR"], "isolated-target")

    def test_patch_matches_the_reviewed_pin(self):
        self.assertEqual(INSTALLER.VERSION, "0.37.5")
        self.assertEqual(INSTALLER.SOURCE_COMMIT, "94f7cf7662e4b010009a660a03c4c5bd4a5e3b95")
        self.assertEqual(INSTALLER.SOURCE_SHA256, "580544da47d6d791567bde456a9d121e70c25d6f5384ffb3b8c17382e06da14e")
        INSTALLER.verify(INSTALLER.PATCH, INSTALLER.PATCH_SHA256)
        patch = INSTALLER.PATCH.read_text()
        self.assertIn("analysis.cover.remove(&line)", patch)
        self.assertIn("actual LLVM regions remain usable", patch)
        self.assertIn("unforce_let_else_header", patch)
        self.assertIn("let_else_shared_executable_rows_keep_synthetic_force_coverage", patch)

    def test_valid_offline_archive_needs_no_network(self):
        with tempfile.TemporaryDirectory() as directory:
            archive = Path(directory) / "source.tar.gz"
            archive.write_bytes(b"pinned source")
            expected = hashlib.sha256(archive.read_bytes()).hexdigest()
            with mock.patch.object(INSTALLER, "urlopen") as fetch:
                INSTALLER.download(archive, expected=expected)
            fetch.assert_not_called()

    def test_bad_offline_archive_fails_without_network_fallback(self):
        with tempfile.TemporaryDirectory() as directory:
            archive = Path(directory) / "source.tar.gz"
            archive.write_bytes(b"wrong source")
            with mock.patch.object(INSTALLER, "urlopen") as fetch:
                with self.assertRaisesRegex(RuntimeError, "Checksum mismatch"):
                    INSTALLER.download(archive, expected="0" * 64)
            fetch.assert_not_called()

    def test_transient_download_retries_then_checks_digest(self):
        body = b"pinned archive"
        unavailable = HTTPError("https://example.invalid", 503, "unavailable", {}, None)
        with tempfile.TemporaryDirectory() as directory:
            archive = Path(directory) / "source.tar.gz"
            with mock.patch.object(INSTALLER, "urlopen", side_effect=[unavailable, io.BytesIO(body)]) as fetch:
                with mock.patch.object(INSTALLER.time, "sleep"):
                    INSTALLER.download(archive, expected=hashlib.sha256(body).hexdigest())
            self.assertEqual(fetch.call_count, 2)
            self.assertEqual(archive.read_bytes(), body)
            self.assertFalse(archive.with_suffix(".gz.part").exists())

    def test_unpinned_download_is_never_promoted(self):
        with tempfile.TemporaryDirectory() as directory:
            archive = Path(directory) / "source.tar.gz"
            with mock.patch.object(INSTALLER, "urlopen", return_value=io.BytesIO(b"wrong bytes")):
                with self.assertRaisesRegex(RuntimeError, "Checksum mismatch"):
                    INSTALLER.download(archive, expected="0" * 64)
            self.assertFalse(archive.exists())
            self.assertFalse(archive.with_suffix(".gz.part").exists())

    def test_permanent_http_error_does_not_retry(self):
        absent = HTTPError("https://example.invalid", 404, "absent", {}, None)
        with tempfile.TemporaryDirectory() as directory:
            with mock.patch.object(INSTALLER, "urlopen", side_effect=absent) as fetch:
                with self.assertRaises(HTTPError):
                    INSTALLER.download(Path(directory) / "source.tar.gz")
            self.assertEqual(fetch.call_count, 1)

    def test_cache_requires_matching_identity_and_binary(self):
        with tempfile.TemporaryDirectory() as directory:
            install = Path(directory)
            binary = install / "bin/cargo-tarpaulin"
            binary.parent.mkdir()
            binary.write_bytes(b"audited binary")
            identity = {"source_commit": INSTALLER.SOURCE_COMMIT, "rustc": "pinned host"}
            metadata = dict(identity, source_analysis_tests="passed", compiler_input_controls="passed", unreachable_guard_controls="passed", inline_cfg_controls="passed", nested_cfg_controls="passed", error_guard_controls="passed", binary_sha256=INSTALLER.digest(binary))
            (install / "manifest.json").write_text(json.dumps(metadata))
            self.assertTrue(INSTALLER.cached(install, identity))
            metadata.pop("error_guard_controls")
            (install / "manifest.json").write_text(json.dumps(metadata))
            self.assertFalse(INSTALLER.cached(install, identity))
            metadata["error_guard_controls"] = "passed"
            metadata.pop("nested_cfg_controls")
            (install / "manifest.json").write_text(json.dumps(metadata))
            self.assertFalse(INSTALLER.cached(install, identity))
            metadata["nested_cfg_controls"] = "passed"
            metadata.pop("inline_cfg_controls")
            (install / "manifest.json").write_text(json.dumps(metadata))
            self.assertFalse(INSTALLER.cached(install, identity))
            metadata["inline_cfg_controls"] = "passed"
            metadata.pop("compiler_input_controls")
            (install / "manifest.json").write_text(json.dumps(metadata))
            self.assertFalse(INSTALLER.cached(install, identity))
            metadata["compiler_input_controls"] = "passed"
            metadata.pop("unreachable_guard_controls")
            (install / "manifest.json").write_text(json.dumps(metadata))
            self.assertFalse(INSTALLER.cached(install, identity))
            metadata["unreachable_guard_controls"] = "passed"
            (install / "manifest.json").write_text(json.dumps(metadata))
            self.assertFalse(INSTALLER.cached(install, dict(identity, rustc="another host")))
            binary.write_bytes(b"different binary")
            self.assertFalse(INSTALLER.cached(install, identity))


if __name__ == "__main__":
    unittest.main()
